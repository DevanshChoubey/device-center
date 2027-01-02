// The requests at connect (firmware version, device state, noise control) and the reading of
// their answers are facts from BudsLink (https://github.com/maniacx/BudsLink),
// edifierBuds/edifierBudsSocket.js (`postConnectInitialization` :41-54, `_handleFrame`
// :209-313), commit c7d169b7d2a2e5b570cb2ae7fd01c72b4b26d7d5. The code is ours; see
// `docs/edifier-id-audit.md` for the evidence.
// Copyright (C) maniacx and BudsLink contributors. GPL-3.0-or-later.

//! The Edifier session. `docs/edifier-id-audit.md` names the evidence.
//!
//! - At connect the firmware version, the device state (the batteries) and noise control are asked
//!   for, in that order, as in the X5 Pro log. What has no answer within 5 s is `NoReply`.
//! - The earbuds also send the device state and noise control on their own when they change (the
//!   X5 Pro log; marcwgls on a `NeoBuds` Pro 3), so both are `Live`. A refresh asks both again.
//! - What is asked and changed is the model's `dc_protocol::edifier::catalog` entry. A device whose
//!   model is not known has the X5 Pro's: noise control in group `17` and nothing else.
//! - A named model is asked one question every 350 ms, because an Atom Max left a request unanswered
//!   when they came close together (edifier-atom-max, b8dd216, L56).
//! - A setting is changed only after the device reported its value on this link. For noise control,
//!   the earbuds report the new mode on their own;
//!   that report, within 5 s, confirms the change. The answer to a change itself (`C1`, `09`, `C4`)
//!   does not: if the change is not confirmed by then, the setting is asked once more. The sound mode
//!   and the equalizer are confirmed by that question's answer alone. A value asked for that is
//!   already the reported one is confirmed without sending anything.
//! - A device taken to scramble its payloads that sends them plain (as an Atom Max does) has an error
//!   for what it said, and nothing decoded.
//! - Charging is not read: what BudsLink takes for it is the case's presence on a `NeoBuds` Pro 3.
//! - There is no silence check (rule H6): nobody showed that idle earbuds answer.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{
    Battery, Clock, Freshness, LinkState, Part, PartReading, ReadError, Reading, WriteState,
};
use dc_protocol::edifier::catalog::{BatterySource, EdifierModel, Protocol, UNKNOWN, row};
use dc_protocol::edifier::frame::{Decoder, Frame};
use dc_protocol::edifier::guard::encode_for;
use dc_protocol::edifier::menus::menu;
use dc_protocol::edifier::messages::{
    About, Batteries, Message, Noise, Request, Touched, decode_for,
};
use dc_protocol::edifier::touch::{self, Gesture, TouchAction, TouchRow};
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span, warn};

use self::values::{
    bad_length, chosen, keep_pending, ldac, no_reply, not_read_yet, own, reading, settle, start,
    start_and_ask,
};
use super::SessionCommand;
use super::reading::{first_read_over, observe, time_out, update};
use super::sony_v1::SessionEnd;
use crate::edifier::{
    EdifierReadings, EdifierSetting, PARTS, SINGLE, TouchReading, edifier_model_unreadable,
};
use crate::saved_curves::{Curves, unreadable};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT, Setting, WriteOutcome};

/// What an invalid noise control mode is called.
const NOISE: &str = "noise control mode";
/// What an invalid sound mode is called.
const SOUND: &str = "sound mode";
/// What an invalid equalizer preset is called.
const EQUALIZER: &str = "equalizer preset";
/// The equalizer preset byte that means none is in use (remEDIFIER `EqualizerValue.cs` L55, 6c4b99f).
const EQ_NONE: u8 = 0xFF;
/// How long a named model is given before the next question.
const GAP: Duration = Duration::from_millis(350);
/// The answer of a group whose modes are not known.
/// Why noise control is not asked of a listed model whose capability answer names no group.
const OWN_LIST: &str = "this tap or hold is set to something device-center does not set, so it could not be put back; change it \
    in Edifier's app";
/// What the power-off timer is called.
const TIMER: &str = "power-off timer";
const NO_TIMER: &str =
    "these earbuds do not say that they have a power-off timer device-center knows";
const UNKNOWN_TIMER: &str = "the power-off timer reads a time device-center does not set, so it could not be put back; it is \
    not changed";
const TAPS_DAMAGED: &str = "edifier-taps.json in device-center's data folder cannot be read; move that file away, then try \
    again";
const TIMERS_DAMAGED: &str = "power-off-timers.json in device-center's data folder cannot be read; move that file away, then \
    try again";
const TIMER_NOT_KEPT: &str =
    "device-center could not keep what the power-off timer says now, so it is not changed";
const NOT_KEPT: &str =
    "device-center could not keep what this tap or hold does now, so it is not changed";
const NO_GROUP: &str =
    "these earbuds do not say that they have noise control device-center knows, so it is not asked";
const OTHER_GROUP: &str = "these earbuds use noise control modes device-center does not know";

/// [`run_edifier_model`] for a device whose model is not known.
#[cfg(test)]
pub(crate) async fn run_edifier(
    link: Link,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    run_edifier_model(link, &UNKNOWN, clock, state, commands, Curves::default()).await
}

/// Drives one Edifier device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped). On return every value is stale.
pub(crate) async fn run_edifier_model(
    link: Link,
    model: &'static EdifierModel,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    kept: Curves,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        clock,
        state,
        commands,
        decoder: Decoder::of(model.protocol.dialect),
        model,
        protocol: *model.protocol,
        questions: VecDeque::new(),
        next_question: None,
        wait_until: None,
        write: None,
        initialised: false,
        noise_named: false,
        touch: None,
        capability_seen: false,
        timer: None,
        kept,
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

/// The change in flight.
#[derive(Debug)]
struct Write {
    /// The setting asked for.
    change: EdifierSetting,
    /// When it is given up.
    due: Instant,
    /// The setting was asked for again after the device's answer to the change.
    asked: bool,
    /// A tap, a hold or the timer is read once more before its change goes out, which has not gone yet.
    fresh: bool,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    decoder: Decoder,
    model: &'static EdifierModel,
    /// What the device speaks and has: the model's, with the noise modes of the group it reports.
    protocol: Protocol,
    /// What is still to be asked, and when the next one goes out.
    questions: VecDeque<Request>,
    next_question: Option<Instant>,
    /// What has not come by this time had no reply.
    wait_until: Option<Instant>,
    write: Option<Write>,
    /// The device sent something we read.
    initialised: bool,
    /// The capability answer named a noise control group that has a menu. Only then is a listed model asked about noise
    /// control: some earbuds drop the link at that question.
    noise_named: bool,
    /// The group of the taps and holds that the capability answer named, if its list is known.
    touch: Option<u8>,
    /// The capability answer came on this link.
    capability_seen: bool,
    /// The menu of the power-off timer that the capability answer named.
    timer: Option<u8>,
    /// Where what a tap or the timer said before a change is kept.
    kept: Curves,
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
        let version = self.protocol.version.then_some(Request::Version);
        self.ask(version.into_iter().chain(self.changing())).await?;
        loop {
            if self.wait_until.is_none() {
                first_read_over(&self.state);
            }
            let due = [
                self.next_question,
                self.wait_until,
                self.write.as_ref().map(|w| w.due),
            ];
            tokio::select! {
                bytes = self.rx.recv() => self.receive(&bytes.ok_or(Stop::LinkLost)?).await?,
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply).await?,
                    Some(SessionCommand::Refresh) => self.refresh().await?,
                    Some(SessionCommand::Allow(tried)) => self.allow(tried).await?,
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer().await?,
            }
        }
    }

    /// The questions about what can change: all a refresh asks.
    fn changing(&self) -> Vec<Request> {
        let p = self.protocol;
        let touched = self.touch_rows().map(|(group, row)| Request::Touch {
            group,
            gesture: row.gesture,
        });
        [
            Some(p.battery_command()),
            (p.noise.is_none() && p.asks_group && !self.noise_named).then_some(Request::Capability),
            (p.noise.is_some() || self.noise_named).then_some(Request::NoiseControl),
            p.sound_modes.map(|_| Request::SoundMode),
            p.equalizer.map(|_| Request::Equalizer),
            p.ldac.then_some(Request::Ldac),
        ]
        .into_iter()
        .flatten()
        .chain(touched)
        .chain(self.timer.map(|_| Request::Timer))
        .collect()
    }

    /// The taps and holds of the group the earbuds named.
    fn touch_rows(&self) -> impl Iterator<Item = (u8, &'static TouchRow)> {
        let named = self
            .touch
            .and_then(|group| Some((group, touch::group(group)?)));
        named
            .into_iter()
            .flat_map(|(group, rows)| rows.iter().map(move |row| (group, row)))
    }

    /// The row of `gesture` in the group the earbuds named.
    fn touch_row(&self, gesture: Gesture) -> Option<(u8, &'static TouchRow)> {
        self.touch_rows().find(|(_, row)| row.gesture == gesture)
    }

    /// Asks `questions` at connect: at once when the model is not known (as in the X5 Pro log), or
    /// spaced by [`GAP`]. What has no answer 5 s after the last one had no reply.
    async fn ask(&mut self, questions: impl Iterator<Item = Request>) -> Result<(), Stop> {
        self.questions.extend(questions);
        let mut until = Instant::now();
        if self.model == &UNKNOWN {
            self.ask_all().await?;
        } else {
            let gaps = u32::try_from(self.questions.len().saturating_sub(1)).unwrap_or(0);
            until = until.checked_add(GAP.saturating_mul(gaps)).unwrap_or(until);
            self.ask_next().await?;
        }
        self.wait_until = Some(until.checked_add(REPLY_WAIT).unwrap_or(until));
        Ok(())
    }

    async fn refresh(&mut self) -> Result<(), Stop> {
        // Questions still waiting are a refresh already.
        if !self.questions.is_empty() {
            return Ok(());
        }
        self.questions.extend(self.changing());
        if self.model == &UNKNOWN {
            self.ask_all().await
        } else {
            self.ask_next().await
        }
    }

    /// Uses the other row of the model, if it has one.
    async fn allow(&mut self, tried: bool) -> Result<(), Stop> {
        if let Some(model) = row(self.model.name, tried) {
            self.model = model;
            self.protocol = *model.protocol;
            self.refresh().await?;
        }
        Ok(())
    }

    async fn ask_all(&mut self) -> Result<(), Stop> {
        while let Some(question) = self.questions.pop_front() {
            self.send(question).await?;
        }
        Ok(())
    }

    /// Sends the next question, and leaves the rest for later.
    async fn ask_next(&mut self) -> Result<(), Stop> {
        if let Some(question) = self.questions.pop_front() {
            self.send(question).await?;
        }
        self.next_question = (!self.questions.is_empty())
            .then(|| Instant::now().checked_add(GAP))
            .flatten();
        Ok(())
    }

    /// Link up: values of an earlier link are stale, and what failed then is not read yet.
    fn start(&mut self) {
        let now = self.clock.now();
        let model = self.model;
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
            s.make_stale(now);
            if s.edifier.is_none() {
                edifier_model_unreadable(s, model, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading);
            }
            not_read_yet(&mut s.firmware);
            if let Some(e) = s.edifier.as_mut() {
                not_read_yet(&mut e.noise_control);
                not_read_yet(&mut e.sound_mode);
                not_read_yet(&mut e.equalizer);
                not_read_yet(&mut e.ldac);
                not_read_yet(&mut e.power_off);
                for one in &mut e.touch {
                    not_read_yet(&mut one.reading);
                }
            }
        });
    }

    async fn send(&self, request: Request) -> Result<(), Stop> {
        match encode_for(&self.protocol, request) {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(())
            }
        }
    }

    async fn timer(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        if self.next_question.is_some_and(|at| at <= now) {
            self.ask_next().await?;
        }
        if self.wait_until.is_some_and(|at| at <= now) {
            self.wait_until = None;
            self.state.send_modify(|s| {
                for part in &mut s.battery {
                    no_reply(&mut part.reading);
                }
                no_reply(&mut s.firmware);
                if let Some(e) = s.edifier.as_mut() {
                    no_reply(&mut e.noise_control);
                    no_reply(&mut e.sound_mode);
                    no_reply(&mut e.equalizer);
                    no_reply(&mut e.ldac);
                    no_reply(&mut e.power_off);
                    for one in &mut e.touch {
                        no_reply(&mut one.reading);
                    }
                }
            });
        }
        if self.write.as_ref().is_some_and(|w| w.due <= now) {
            self.not_confirmed();
        }
        Ok(())
    }

    async fn receive(&mut self, bytes: &[u8]) -> Result<(), Stop> {
        for frame in self.decoder.push(bytes) {
            self.frame(&frame).await?;
        }
        Ok(())
    }

    async fn frame(&mut self, frame: &Frame) -> Result<(), Stop> {
        // Only the command is logged: other frames carry the name, the address or a song title.
        debug!(command = frame.command, "frame");
        let freshness = Freshness::Live {
            received_at: self.clock.now(),
        };
        // What only answers a question of ours, and is never known to be sent on its own.
        let answer = Freshness::Snapshot {
            read_at: self.clock.now(),
        };
        let message = decode_for(&self.protocol, frame);
        self.initialised |= !matches!(message, Message::Other(_));
        match message {
            // The timer is asked after its change whether or not that is answered.
            Message::Other(_) | Message::TimerSet => {}
            Message::Plain { about, first } => self.sent_plain(about, first),
            Message::DeviceState(batteries) => {
                // Headphones that are asked for one battery have no left, right and case.
                if self.protocol.battery == BatterySource::DeviceState {
                    self.batteries(batteries, freshness);
                }
            }
            Message::HeadsetState(level) => self.single(reading(level, freshness)),
            Message::Battery(level) => self.single(match level {
                Ok(level) => reading(level, answer),
                Err(len) => bad_length("battery length", len),
            }),
            Message::SoundMode(byte) => self.sound_mode(byte, answer),
            Message::Equalizer(byte) => self.equalizer(byte, answer),
            Message::Ldac(byte) => self.readings(|e| e.ldac = ldac(byte, answer)),
            Message::NoiseControl(noise) => self.noise_control(noise, freshness),
            Message::NoiseSet(_) => self.taken(Request::NoiseControl).await?,
            Message::Capability(said) => {
                let said = said.ok();
                self.capability_seen |= said.is_some();
                if said.is_some_and(|c| c.touch.is_none()) {
                    self.readings(|e| e.touch.clear());
                }
                self.name_touch(said.and_then(|c| c.touch));
                if let Some(said) = said {
                    self.name_timer(said.timer);
                }
                self.capability(said.and_then(|c| c.noise));
            }
            Message::Touch(said) => self.touched(said, answer).await?,
            Message::TouchSet => {
                if let Some(question) = self.write.as_ref().and_then(|w| self.question_of(w.change))
                    && matches!(question, Request::Touch { .. })
                {
                    self.taken(question).await?;
                }
            }
            Message::Timer(minutes) => self.timer_said(minutes, answer).await?,
            Message::SoundModeSet => self.taken(Request::SoundMode).await?,
            Message::EqualizerSet => self.taken(Request::Equalizer).await?,
            Message::Version(numbers) => {
                let text = numbers
                    .iter()
                    .map(u8::to_string)
                    .collect::<Vec<_>>()
                    .join(".");
                self.state.send_modify(|s| {
                    s.firmware = Reading::Value {
                        value: text,
                        freshness: answer,
                    };
                });
            }
        }
        Ok(())
    }

    /// An answer this session cannot read, because the device does not scramble its payloads as the
    /// models it is taken for do: what the answer was about is an error, never a decoded value.
    fn sent_plain(&self, about: About, first: u8) {
        let error = ReadError::InvalidValue {
            what: "payload encoding",
            raw: u32::from(first),
        };
        self.state.send_modify(|s| match about {
            About::DeviceState => {
                for part in &mut s.battery {
                    part.reading = Reading::Error(error.clone());
                }
            }
            About::NoiseControl => {
                if let Some(e) = s.edifier.as_mut() {
                    e.noise_control = Reading::Error(error.clone());
                }
            }
            About::Version => s.firmware = Reading::Error(error.clone()),
        });
    }

    /// The device took a change; ask what it reports now, once, if it has not yet.
    async fn taken(&mut self, question: Request) -> Result<(), Stop> {
        let asks = self.write.as_ref().and_then(|w| self.question_of(w.change));
        if let Some(write) = self.write.as_mut()
            && !write.asked
            && asks == Some(question)
        {
            write.asked = true;
            self.send(question).await?;
        }
        Ok(())
    }

    /// The one battery of headphones. A device whose model is not known turns out to be headphones
    /// by saying so.
    fn single(&self, reading: Reading<Battery>) {
        self.state.send_modify(|s| {
            s.parts = &SINGLE;
            s.battery = vec![PartReading {
                part: Part::Single,
                reading,
            }];
        });
    }

    /// The device state: left, right and case together.
    fn batteries(&self, batteries: Result<Batteries, usize>, freshness: Freshness) {
        self.state.send_modify(|s| match batteries {
            Ok(b) => {
                s.parts = &PARTS;
                s.battery = [
                    (Part::Left, b.left),
                    (Part::Right, b.right),
                    (Part::Case, b.case),
                ]
                .map(|(part, level)| PartReading {
                    part,
                    reading: reading(level, freshness),
                })
                .to_vec();
            }
            Err(len) => {
                for slot in &mut s.battery {
                    slot.reading = Reading::Error(ReadError::InvalidValue {
                        what: "device state length",
                        raw: u32::try_from(len).unwrap_or(u32::MAX),
                    });
                }
            }
        });
    }

    fn sound_mode(&mut self, byte: Result<u8, usize>, freshness: Freshness) {
        let value = chosen(self.protocol.sound_modes, byte, SOUND, "sound mode length");
        let wanted = self.write.as_ref().and_then(|w| match w.change {
            EdifierSetting::SoundMode(mode) => Some(mode),
            EdifierSetting::NoiseControl(_)
            | EdifierSetting::Equalizer(_)
            | EdifierSetting::Touch(..)
            | EdifierSetting::PutBackTouch(_)
            | EdifierSetting::PowerOffTimer(_)
            | EdifierSetting::PutBackPowerOffTimer => None,
        });
        self.report(value, wanted, freshness, |e| &mut e.sound_mode);
    }

    fn equalizer(&mut self, byte: Result<u8, usize>, freshness: Freshness) {
        let value = if byte == Ok(EQ_NONE) {
            Err(Reading::Error(ReadError::NotReported))
        } else {
            chosen(self.protocol.equalizer, byte, EQUALIZER, "equalizer length")
        };
        let wanted = self.write.as_ref().and_then(|w| match w.change {
            EdifierSetting::Equalizer(preset) => Some(preset),
            EdifierSetting::NoiseControl(_)
            | EdifierSetting::SoundMode(_)
            | EdifierSetting::Touch(..)
            | EdifierSetting::PutBackTouch(_)
            | EdifierSetting::PowerOffTimer(_)
            | EdifierSetting::PutBackPowerOffTimer => None,
        });
        self.report(value, wanted, freshness, |e| &mut e.equalizer);
    }

    fn noise_control(&mut self, noise: Result<Noise, usize>, freshness: Freshness) {
        // A model without noise control is never asked, and what it says of it is not read.
        if self.protocol.noise.is_none() && self.protocol.asks_group {
            self.learn_group(noise.ok());
        }
        let Some(known) = self.protocol.noise else {
            return;
        };
        let value = match noise {
            Ok(n) if n.group != known.group => Err(Reading::Unsupported {
                reason: OTHER_GROUP.to_owned(),
            }),
            other => chosen(
                Some(known.modes),
                other.map(|n| n.mode),
                NOISE,
                "noise control length",
            ),
        };
        let wanted = self.write.as_ref().and_then(|w| match w.change {
            EdifierSetting::NoiseControl(mode) => Some(mode),
            EdifierSetting::SoundMode(_)
            | EdifierSetting::Equalizer(_)
            | EdifierSetting::Touch(..)
            | EdifierSetting::PutBackTouch(_)
            | EdifierSetting::PowerOffTimer(_)
            | EdifierSetting::PutBackPowerOffTimer => None,
        });
        self.report(value, wanted, freshness, |e| &mut e.noise_control);
    }

    /// The capability answer named the group of the taps and holds: each is listed and asked for, once.
    fn name_touch(&mut self, group: Option<u8>) {
        let Some(group) = group.filter(|g| self.touch.is_none() && touch::group(*g).is_some())
        else {
            return;
        };
        self.touch = Some(group);
        let readings: Vec<_> = self
            .touch_rows()
            .map(|(_, row)| {
                let mut choices: Vec<TouchAction> = Vec::new();
                for (_, action) in row.actions {
                    if action.writable() && !choices.contains(action) {
                        choices.push(*action);
                    }
                }
                TouchReading {
                    gesture: row.gesture,
                    reading: Reading::Error(ReadError::NotReadYet),
                    choices,
                    before: None,
                }
            })
            .collect();
        self.readings(|e| e.touch = readings);
        let asks: Vec<_> = self
            .touch_rows()
            .map(|(group, row)| Request::Touch {
                group,
                gesture: row.gesture,
            })
            .collect();
        self.ask_later(asks);
    }

    /// Asks `questions` after what waits already, and gives them their time.
    fn ask_later(&mut self, questions: Vec<Request>) {
        self.questions.extend(questions);
        let now = Instant::now();
        self.next_question
            .get_or_insert(now.checked_add(GAP).unwrap_or(now));
        let waiting = u32::try_from(self.questions.len()).unwrap_or(1);
        let until = now
            .checked_add(GAP.saturating_mul(waiting).saturating_add(REPLY_WAIT))
            .unwrap_or(now);
        self.wait_until = Some(self.wait_until.map_or(until, |at| at.max(until)));
    }

    /// What one tap or hold does. An action that is not in the group's list for it, one that names an entry of a list of its
    /// own that the list does not expect, and an answer of another length are not read as anything: what was shown before is
    /// not what it does now. A change that waits ends then.
    async fn touched(
        &mut self,
        said: Result<Touched, usize>,
        freshness: Freshness,
    ) -> Result<(), Stop> {
        let Ok(said) = said else {
            return Ok(());
        };
        let Some((group, row)) = self
            .touch_rows()
            .find(|(_, r)| r.gesture.wire() == said.gesture)
        else {
            return Ok(());
        };
        let gesture = row.gesture;
        let Some(at) = self
            .state
            .borrow()
            .edifier
            .as_ref()
            .and_then(|e| e.touch.iter().position(|t| t.gesture == gesture))
        else {
            return Ok(());
        };
        let value = said
            .action
            .and_then(|number| row.action(number))
            .filter(|a| !a.writable() || matches!(said.entry, None | Some(0)))
            .ok_or_else(|| ReadError::InvalidValue {
                what: "action of a tap or hold",
                raw: u32::from(said.action.unwrap_or_default()),
            });
        let (wanted, fresh) = match self.write.as_ref() {
            Some(w) => match w.change {
                EdifierSetting::Touch(g, action) if g == gesture => {
                    (Some(action), w.fresh.then_some(action))
                }
                EdifierSetting::Touch(..)
                | EdifierSetting::PutBackTouch(_)
                | EdifierSetting::PowerOffTimer(_)
                | EdifierSetting::PutBackPowerOffTimer
                | EdifierSetting::NoiseControl(_)
                | EdifierSetting::SoundMode(_)
                | EdifierSetting::Equalizer(_) => (None, None),
            },
            None => (None, None),
        };
        let value = match value {
            Ok(value) => value,
            Err(error) => {
                self.tap_at(at, |one| one.reading = Reading::Error(error));
                if wanted.is_some() {
                    match fresh {
                        Some(_) => self.fail(ApiError::Refused { reason: OWN_LIST }),
                        None => self.conclude(WriteOutcome::NotConfirmed),
                    }
                }
                return Ok(());
            }
        };
        if let Some(target) = fresh {
            let tap = (at, group, gesture);
            return self.change_after_read(tap, value, target, freshness).await;
        }
        let device = self.state.borrow().id;
        // The earbuds show the old action again on their own or after a put back: it need not be kept. Not while another change
        // of this tap waits, as a late answer may be from before it.
        if wanted.is_none_or(|w| w == value)
            && self.kept.tap_before(device, group, gesture) == Some(value)
            && let Err(error) = self.kept.drop_tap(device, group, gesture)
        {
            debug!(%error, "the old action of a tap stays on the disk");
        }
        self.show_before(at, group, gesture, value);
        self.report_at(Ok(value), wanted, freshness, at);
        Ok(())
    }

    /// The read right before a change has come: `value` is kept on the disk, and only then is `target` sent.
    async fn change_after_read(
        &mut self,
        (at, group, gesture): (usize, u8, Gesture),
        value: TouchAction,
        target: TouchAction,
        freshness: Freshness,
    ) -> Result<(), Stop> {
        let device = self.state.borrow().id;
        if value == target {
            self.tap_at(at, |one| settle(&mut one.reading, value, freshness));
            self.conclude(WriteOutcome::Confirmed);
        } else if !value.writable() {
            self.tap_at(at, |one| settle(&mut one.reading, value, freshness));
            self.fail(ApiError::Refused { reason: OWN_LIST });
        } else if let Err(error) = self.kept.keep_tap(device, group, gesture, value) {
            warn!(%error, "the old action of a tap was not kept");
            self.tap_at(at, |one| settle(&mut one.reading, value, freshness));
            let reason = if unreadable(&error) {
                TAPS_DAMAGED
            } else {
                NOT_KEPT
            };
            self.fail(ApiError::Refused { reason });
        } else {
            self.tap_at(at, |one| keep_pending(&mut one.reading, value, freshness));
            if let Some(write) = self.write.as_mut() {
                write.fresh = false;
            }
            self.show_before(at, group, gesture, value);
            self.send(Request::SetTouch {
                group,
                gesture,
                action: target,
            })
            .await?;
        }
        Ok(())
    }

    /// Changes the tap or hold at `at` of the list.
    fn tap_at(&self, at: usize, change: impl FnOnce(&mut TouchReading)) {
        self.readings(|e| {
            if let Some(one) = e.touch.get_mut(at) {
                change(one);
            }
        });
    }

    /// Shows what the tap did before this app changed it, while that is something else than it does now.
    fn show_before(&self, at: usize, group: u8, gesture: Gesture, now: TouchAction) {
        let device = self.state.borrow().id;
        let before = self
            .kept
            .tap_before(device, group, gesture)
            .filter(|b| *b != now);
        self.tap_at(at, |one| one.before = before);
    }

    /// Ends the change in flight with `error`.
    fn fail(&mut self, error: ApiError) {
        if let Some(write) = self.write.take() {
            let _ = write.reply.send(Err(error));
        }
    }

    /// [`Self::report`] for the tap or hold at `at` of the list.
    fn report_at(
        &mut self,
        value: Result<TouchAction, ReadError>,
        wanted: Option<TouchAction>,
        freshness: Freshness,
        at: usize,
    ) {
        let value = match value {
            Ok(value) => value,
            Err(error) => {
                self.tap_at(at, |one| one.reading = Reading::Error(error));
                return;
            }
        };
        let confirms = wanted == Some(value);
        self.readings(|e| {
            if let Some(one) = e.touch.get_mut(at) {
                if wanted.is_some() && !confirms {
                    keep_pending(&mut one.reading, value, freshness);
                } else {
                    observe(&mut one.reading, value, freshness);
                }
            }
        });
        if confirms {
            self.conclude(WriteOutcome::Confirmed);
        }
    }

    /// The question whose answer confirms `change`.
    fn question_of(&self, change: EdifierSetting) -> Option<Request> {
        Some(match change {
            EdifierSetting::NoiseControl(_) => Request::NoiseControl,
            EdifierSetting::SoundMode(_) => Request::SoundMode,
            EdifierSetting::Equalizer(_) => Request::Equalizer,
            EdifierSetting::Touch(gesture, _) | EdifierSetting::PutBackTouch(gesture) => {
                Request::Touch {
                    group: self.touch_row(gesture)?.0,
                    gesture,
                }
            }
            EdifierSetting::PowerOffTimer(_) | EdifierSetting::PutBackPowerOffTimer => {
                Request::Timer
            }
        })
    }

    /// What the device can do. Without a named group with a menu, noise control is never asked of it.
    fn capability(&mut self, group: Option<u8>) {
        if self.protocol.noise.is_some() || !self.protocol.asks_group || self.noise_named {
            return;
        }
        if group.and_then(menu).is_none() {
            self.readings(|e| {
                e.noise_control = Reading::Unsupported {
                    reason: NO_GROUP.to_owned(),
                };
            });
            return;
        }
        self.noise_named = true;
        self.questions.push_back(Request::NoiseControl);
        let now = Instant::now();
        self.next_question
            .get_or_insert(now.checked_add(GAP).unwrap_or(now));
        let until = now
            .checked_add(GAP.saturating_add(REPLY_WAIT))
            .unwrap_or(now);
        self.wait_until = Some(self.wait_until.map_or(until, |at| at.max(until)));
    }

    /// The device's first report names its group, which says what its modes are.
    fn learn_group(&mut self, noise: Option<Noise>) {
        let Some(noise) = noise else {
            return;
        };
        let Some(control) = menu(noise.group) else {
            self.readings(|e| {
                e.noise_control = Reading::Unsupported {
                    reason: OTHER_GROUP.to_owned(),
                };
            });
            return;
        };
        self.protocol.noise = Some(control);
        self.readings(|e| e.noise_modes = control.modes.settable.to_vec());
    }

    /// A report of a setting: it confirms the change in flight to that setting (`wanted`), or keeps
    /// it waiting.
    fn report<T: Copy + PartialEq>(
        &mut self,
        value: Result<T, Reading<WriteState<T>>>,
        wanted: Option<T>,
        freshness: Freshness,
        field: impl FnOnce(&mut EdifierReadings) -> &mut Reading<WriteState<T>>,
    ) {
        let value = match value {
            Ok(value) => value,
            // What we cannot read neither confirms a change nor ends it.
            Err(_) if wanted.is_some() => return,
            Err(shown) => {
                self.readings(|e| *field(e) = shown);
                return;
            }
        };
        match wanted {
            Some(wanted) if wanted == value => {
                self.readings(|e| observe(field(e), value, freshness));
                self.conclude(WriteOutcome::Confirmed);
            }
            Some(_) => self.readings(|e| keep_pending(field(e), value, freshness)),
            None => self.readings(|e| observe(field(e), value, freshness)),
        }
    }

    /// Refuses the change, confirms it at once, or sends it and leaves it waiting.
    async fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) -> Result<(), Stop> {
        // What already arrived cannot be about this change.
        while let Ok(bytes) = self.rx.try_recv() {
            self.receive(&bytes).await?;
        }
        let change = match self.begin(setting) {
            Ok((change, Begin::Send)) => change,
            Ok((_, Begin::AlreadySo)) => {
                let _ = reply.send(Ok(WriteOutcome::Confirmed));
                return Ok(());
            }
            Err(error) => {
                let _ = reply.send(Err(error));
                return Ok(());
            }
        };
        let now = Instant::now();
        let fresh = matches!(
            change,
            EdifierSetting::Touch(..) | EdifierSetting::PowerOffTimer(_)
        );
        self.write = Some(Write {
            change,
            due: now.checked_add(REPLY_WAIT).unwrap_or(now),
            asked: false,
            fresh,
            reply,
        });
        let request = match change {
            EdifierSetting::NoiseControl(mode) => Request::SetNoiseControl(mode),
            EdifierSetting::SoundMode(mode) => Request::SetSoundMode(mode),
            EdifierSetting::Equalizer(preset) => Request::SetEqualizer(preset),
            // The tap is read first; the change goes out once it is known what it does now.
            EdifierSetting::Touch(gesture, _) | EdifierSetting::PutBackTouch(gesture) => {
                let Some((group, _)) = self.touch_row(gesture) else {
                    return Ok(());
                };
                Request::Touch { group, gesture }
            }
            EdifierSetting::PowerOffTimer(_) | EdifierSetting::PutBackPowerOffTimer => {
                Request::Timer
            }
        };
        self.send(request).await
    }

    /// What a change is, what to call it when the device has it but is not known to take this value, and whether the
    /// model has it and takes the value.
    fn needs(&self, change: EdifierSetting) -> (&'static str, &'static str, bool, bool) {
        let p = self.protocol;
        match change {
            EdifierSetting::NoiseControl(mode) => (
                "noise control",
                "changing noise control to this mode",
                p.noise.is_some(),
                p.noise.is_some_and(|n| n.payload(mode).is_some()),
            ),
            EdifierSetting::SoundMode(mode) => (
                SOUND,
                "changing the sound mode to this one",
                p.sound_modes.is_some(),
                p.sound_modes
                    .is_some_and(|c| c.settable_byte(mode).is_some()),
            ),
            EdifierSetting::Equalizer(preset) => (
                "equalizer",
                "changing the equalizer to this preset",
                p.equalizer.is_some(),
                p.equalizer
                    .is_some_and(|c| c.settable_byte(preset).is_some()),
            ),
            // Turned into a change of the tap above.
            EdifierSetting::PutBackTouch(_) => ("touch controls", "putting it back", false, false),
            EdifierSetting::Touch(gesture, action) => {
                let row = self.touch_row(gesture);
                (
                    "touch controls",
                    "changing this tap or hold to that",
                    row.is_some(),
                    row.is_some_and(|(_, r)| r.settable(action).is_some()),
                )
            }
            EdifierSetting::PowerOffTimer(minutes) => (
                TIMER,
                "changing the power-off timer to this",
                self.timer.is_some(),
                self.takes_minutes(minutes),
            ),
            // Turned into a change of the timer above.
            EdifierSetting::PutBackPowerOffTimer => (TIMER, "putting it back", false, false),
        }
    }

    fn begin(&mut self, setting: Setting) -> Result<(EdifierSetting, Begin), ApiError> {
        let model = self.model;
        let mut change = own(setting, model.name)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let now = self.clock.now();
        let p = self.protocol;
        let taps = matches!(
            change,
            EdifierSetting::Touch(..) | EdifierSetting::PutBackTouch(_)
        );
        // Until the earbuds say what they can do, whether they have taps is not known.
        if taps && p.asks_group && !self.capability_seen {
            return Err(ApiError::StateUnknown {
                feature: "touch controls",
            });
        }
        if matches!(
            change,
            EdifierSetting::PowerOffTimer(_) | EdifierSetting::PutBackPowerOffTimer
        ) && p.asks_group
            && !self.capability_seen
        {
            return Err(ApiError::StateUnknown { feature: TIMER });
        }
        if change == EdifierSetting::PutBackPowerOffTimer {
            change = self.old_timer()?;
        }
        if let EdifierSetting::PutBackTouch(gesture) = change {
            let before = self.state.borrow().edifier.as_ref().and_then(|e| {
                let one = e.touch.iter().find(|t| t.gesture == gesture)?;
                one.before
            });
            change = EdifierSetting::Touch(
                gesture,
                before.ok_or(ApiError::Refused {
                    reason: "there is no old action of this tap or hold to put back",
                })?,
            );
        }
        let (feature, changing, has, takes) = self.needs(change);
        if !takes {
            return Err(ApiError::FeatureNotOnModel {
                feature: if has { changing } else { feature },
                model: model.name,
            });
        }
        // What could not be put back is not replaced: an action that names an entry of a list is never written.
        if let EdifierSetting::Touch(gesture, _) = change
            && self.shows_list_action(gesture)
        {
            return Err(ApiError::Refused { reason: OWN_LIST });
        }
        let mut begun = Err(ApiError::StateUnknown { feature });
        self.readings(|e| {
            begun = match change {
                EdifierSetting::NoiseControl(v) => start(&mut e.noise_control, v, now, feature),
                EdifierSetting::SoundMode(v) => start(&mut e.sound_mode, v, now, feature),
                EdifierSetting::Equalizer(v) => start(&mut e.equalizer, v, now, feature),
                EdifierSetting::Touch(gesture, v) => {
                    match e.touch.iter_mut().find(|t| t.gesture == gesture) {
                        // Read once more even where it shows this already.
                        Some(one) => start_and_ask(&mut one.reading, v, now, feature),
                        None => Some(Err(ApiError::StateUnknown { feature })),
                    }
                }
                EdifierSetting::PowerOffTimer(v) => {
                    start_and_ask(&mut e.power_off, v, now, feature)
                }
                EdifierSetting::PutBackTouch(_) | EdifierSetting::PutBackPowerOffTimer => {
                    Some(Err(ApiError::StateUnknown { feature }))
                }
            }
            .unwrap_or(Err(ApiError::FeatureNotOnModel {
                feature,
                model: model.name,
            }));
        });
        begun.map(|begin| (change, begin))
    }

    /// Whether the tap or hold shows an action that this app cannot write.
    fn shows_list_action(&self, gesture: Gesture) -> bool {
        self.state.borrow().edifier.as_ref().is_some_and(|e| {
            e.touch.iter().any(|t| {
                t.gesture == gesture
                    && matches!(
                        &t.reading,
                        Reading::Value {
                            value: WriteState::Confirmed(action)
                                | WriteState::NotConfirmed {
                                    last_confirmed: action,
                                    ..
                                },
                            ..
                        } if !action.writable()
                    )
            })
        })
    }

    /// No report of the value asked for came in time.
    fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        let change = write.change;
        // The read before a change got no answer: nothing was sent.
        if write.fresh && matches!(change, EdifierSetting::PowerOffTimer(_)) {
            self.readings(|e| e.power_off = Reading::Error(ReadError::NoReply));
            self.fail(ApiError::StateUnknown { feature: TIMER });
            return;
        }
        if write.fresh {
            if let EdifierSetting::Touch(gesture, _) = change {
                self.readings(|e| {
                    for one in e.touch.iter_mut().filter(|t| t.gesture == gesture) {
                        one.reading = Reading::Error(ReadError::NoReply);
                    }
                });
            }
            self.fail(ApiError::StateUnknown {
                feature: "touch controls",
            });
            return;
        }
        self.readings(|e| match change {
            EdifierSetting::NoiseControl(_) => update(&mut e.noise_control, time_out),
            EdifierSetting::SoundMode(_) => update(&mut e.sound_mode, time_out),
            EdifierSetting::Equalizer(_) => update(&mut e.equalizer, time_out),
            EdifierSetting::Touch(gesture, _) | EdifierSetting::PutBackTouch(gesture) => {
                for one in e.touch.iter_mut().filter(|t| t.gesture == gesture) {
                    update(&mut one.reading, time_out);
                }
            }
            EdifierSetting::PowerOffTimer(_) | EdifierSetting::PutBackPowerOffTimer => {
                update(&mut e.power_off, time_out);
            }
        });
        self.conclude(WriteOutcome::NotConfirmed);
    }

    fn conclude(&mut self, outcome: WriteOutcome) {
        if let Some(write) = self.write.take() {
            debug!(?outcome, "write finished");
            let _ = write.reply.send(Ok(outcome));
        }
    }

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut EdifierReadings)) {
        self.state.send_modify(|s| {
            if let Some(e) = s.edifier.as_mut() {
                change(e);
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

/// What a change asks of the device.
enum Begin {
    /// Send it.
    Send,
    /// The device reported this value on this link already.
    AlreadySo,
}

/// Resolves at `due`, or never when there is none.
async fn wait_for(due: Option<Instant>) {
    match due {
        Some(due) => sleep_until(due).await,
        None => pending().await,
    }
}

mod power_off;
mod values;

#[cfg(test)]
mod model_tests;
#[cfg(test)]
mod tests;
