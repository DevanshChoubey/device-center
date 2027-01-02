// What the earbuds answer and when they send events are facts read on 2026-12-21 in
// Kindleshard/unofficial-jabra-elite-8-active (commit cb19218), pLum0/JabraLibre (0abedd6) and
// undone37/EarCtl (8ea6751); `docs/jabra-id-audit.md` names the evidence. The code is ours.

//! The Jabra session. `docs/jabra-id-audit.md` names the evidence.
//!
//! - One request is in flight at a time, each with 5 s for its answer. An answer repeats the
//!   request's sequence number, so one that comes too late, or that nobody asked for, is dropped.
//! - The product id is asked first. Only when it is the model's own is anything else sent: the
//!   event subscription (on the two models that were seen to take it), then the questions.
//! - A battery report gives the level of the earbud that holds the link, and a link event says
//!   which one that is. A report can come just before the event of a change, so its levels get
//!   sides only when the link events before and after it agree: every report asks for events
//!   again, which the earbuds answer with a link event. Until then both sides are not reported.
//!   While the earbuds do not reach each other, the other one's level is an old one and is not
//!   shown.
//! - The earbuds announce a changed noise mode with an event that can still carry the old mode, so
//!   the settings are asked for a moment later instead of taken from the event.
//! - Seven models have Qualcomm's frames (`dc_protocol::jabra::gaia`). They are asked first which features they have, and nothing
//!   about another one. Their answers have no sequence number, so an answer is told by its question, and after a question without an answer
//!   the next one to the same question may be the late one: it confirms nothing, and the question is asked once more. Their battery report
//!   names the sides, and they say how far each band of the equalizer goes.
//! - There is no silence check (rule H6): nothing shows that an idle device answers a request.

use std::collections::{BTreeMap, VecDeque};
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, Part, Percent, ReadError, Reading};
use dc_protocol::jabra::bands::Bands;
use dc_protocol::jabra::extra::Extra;
use dc_protocol::jabra::frame::{Decoder, Frame};
use dc_protocol::jabra::gaia;
use dc_protocol::jabra::guard::Refusal;
use dc_protocol::jabra::messages::{
    Answer, Battery, EarbudLink, Event, Request, Side, Switch, Value, answer, event, is_equalizer,
    is_noise, is_switch,
};
use dc_protocol::jabra::models::JabraModel;
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod write;

use self::write::Write;
use super::SessionCommand;
use super::reading::{asked_again, first_read_over};
use super::sony_v1::SessionEnd;
use crate::jabra::{JabraFeature, JabraReadings, jabra_unreadable, jabra_unrecognised, missing};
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
        decoder: if model.is_gaia() {
            Wire::Gaia(gaia::Decoder::new())
        } else {
            Wire::Own(Decoder::new())
        },
        features: Vec::new(),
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
        kept: BTreeMap::new(),
        late: Vec::new(),
        doubtful: false,
        highest_gains: None,
        bands: None,
        write: None,
        initialised: false,
    };
    session.run().instrument(span).await
}

/// The frames of the model.
enum Wire {
    /// Jabra's own.
    Own(Decoder),
    /// Qualcomm's.
    Gaia(gaia::Decoder),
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
    decoder: Wire,
    /// The features the device says it has, on a model that says them.
    features: Vec<u8>,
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
    /// The second byte of a setting that keeps it, as last reported on this link: turning it off sends that byte as it is.
    kept: BTreeMap<Extra, u8>,
    /// The questions without an answer in time, on a model whose answers have no number: the next answer may be the late one.
    late: Vec<Request>,
    /// The answer being read may be such a late one.
    doubtful: bool,
    /// How far each band of the equalizer goes, as the device said.
    highest_gains: Option<[u8; 5]>,
    /// The bands of the equalizer, from a device that says them.
    bands: Option<Bands>,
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
                    // No model has anything to try.
                    Some(SessionCommand::Allow(_)) => {}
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
        self.queue.push_back(self.first_question());
    }

    /// The question that says whether the device is what its name says.
    const fn first_question(&self) -> Request {
        if self.model.is_gaia() {
            Request::Features
        } else {
            Request::ProductId
        }
    }

    /// The bytes of `request`, in the frames of the model.
    fn encode(&self, request: Request) -> Result<Vec<u8>, Refusal> {
        match &self.decoder {
            Wire::Own(_) => request.encode(self.sequence),
            Wire::Gaia(_) => gaia::encode(request),
        }
    }

    /// Whether the device can be asked this: on a model that says its features, only what is one of them.
    fn has(&self, request: Request) -> bool {
        !self.model.is_gaia() || gaia::feature(request).is_some_and(|f| self.features.contains(&f))
    }

    /// Sends the next request if none is in flight.
    async fn pump(&mut self) -> Result<(), Stop> {
        while self.asked.is_none() {
            let Some(request) = self.queue.pop_front() else {
                return Ok(());
            };
            // Events carry sequence number 0, so requests never do.
            self.sequence = self.sequence.checked_add(1).unwrap_or(1);
            match self.encode(request) {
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
        if !self.model.modes().is_empty() {
            self.ask(Request::Mode);
        }
        if self.model.is_gaia() {
            // The steps of the level are known for one highest level only, so that is asked first.
            if self.has(Request::HighestLevel) {
                self.ask(Request::HighestLevel);
            }
            // The bands are shown with their limits, so these come first.
            if self.has(Request::HighestGains) {
                self.ask(Request::HighestGains);
            }
        } else {
            if self.model.has_hear_through_level() {
                self.ask(Request::Level);
            }
            self.ask(Request::Equalizer);
        }
        for switch in self.model.switches() {
            if self.has(Request::Switch(*switch)) {
                self.ask(Request::Switch(*switch));
            }
        }
        for extra in self.model.extras() {
            if self.has_extra(*extra) {
                self.ask(Request::Extra(*extra));
            }
        }
    }

    /// Whether the device has `extra`, as far as its list says. `HearThrough` alone is for one without the other noise modes.
    fn has_extra(&self, extra: Extra) -> bool {
        self.has(Request::Extra(extra))
            && !(extra == Extra::HearThroughAlone && self.has(Request::Extra(Extra::NoiseModes)))
    }

    fn refresh(&mut self) {
        match self.identity {
            Identity::Confirmed => {
                self.ask_all();
            }
            Identity::Asked | Identity::Other => self.ask(self.first_question()),
        }
    }

    /// Something had its time.
    fn timer(&mut self) {
        let now = Instant::now();
        if let Some(asked) = self.asked.filter(|a| a.due <= now) {
            self.asked = None;
            debug!(request = ?asked.request, "no answer");
            if self.model.is_gaia()
                && !self.is_change(asked.request)
                && !self.late.contains(&asked.request)
            {
                self.late.push(asked.request);
            }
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
            Request::ProductId | Request::Features if self.identity == Identity::Confirmed => {}
            Request::ProductId | Request::Features => match failure {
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
            Request::Level | Request::HighestLevel => {
                self.readings(|j| failure.put(&mut j.hear_through_level));
            }
            Request::Equalizer | Request::HighestGains => {
                self.readings(|j| failure.put(&mut j.equalizer));
            }
            Request::Switch(switch) => self.readings(|j| failure.put(j.switch_mut(switch))),
            Request::Extra(extra) => self.readings(|j| {
                if let Some(reading) = j.extras.get_mut(&extra) {
                    failure.put(reading);
                }
            }),
            // Without the subscription no link event comes, and the levels stay without a side.
            Request::Subscribe
            | Request::Reports(_)
            | Request::SetSwitch(..)
            | Request::SetExtra { .. }
            | Request::SetMode(_)
            | Request::SetLevel(_)
            | Request::EqualizerOn
            | Request::SetGains(..)
            | Request::SetEqualizer(_)
            | Request::SetCurve(_) => {}
        }
    }

    fn receive(&mut self, bytes: &[u8]) {
        match &mut self.decoder {
            Wire::Own(decoder) => {
                for frame in decoder.push(bytes) {
                    if let Some(event) = event(&frame) {
                        self.event(event);
                    } else {
                        self.reply(&frame);
                    }
                }
            }
            Wire::Gaia(decoder) => {
                for frame in decoder.push(bytes) {
                    if let Some(feature) = gaia::report(&frame) {
                        self.report_of(feature);
                    } else {
                        let answered = self
                            .asked
                            .map(|a| (a.request, gaia::answer(a.request, &frame)));
                        self.answered(answered, frame.command);
                    }
                }
            }
        }
    }

    /// A report that something of this feature changed: it is asked for, as the report does not always say all of it.
    fn report_of(&mut self, feature: u8) {
        if self.identity != Identity::Confirmed {
            return;
        }
        if gaia::is_battery(feature) {
            self.ask(Request::Battery);
        } else {
            self.changed();
        }
    }

    /// A frame that is no event we read: the answer to the request in flight, or dropped.
    fn reply(&mut self, frame: &Frame) {
        let answered = self
            .asked
            .filter(|a| a.sequence == frame.sequence)
            .map(|a| (a.request, answer(a.request, frame)));
        self.answered(answered, u16::from(frame.command));
    }

    /// What a frame says to the request in flight, if it is about that.
    fn answered(&mut self, answered: Option<(Request, Answer)>, command: u16) {
        match answered {
            None | Some((_, Answer::Unrelated)) => {
                // Never the payload.
                debug!(command, "ignored");
                return;
            }
            Some((request, Answer::Value(value))) => {
                self.asked = None;
                self.doubtful = self.was_late(request);
                self.value(request, value);
                if self.doubtful && !self.reads_back(request) {
                    self.ask(request);
                }
                self.doubtful = false;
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

    /// Whether an earlier `request` had no answer, so that this one may be its. It is so once.
    fn was_late(&mut self, request: Request) -> bool {
        let at = self.late.iter().position(|late| *late == request);
        at.map(|at| self.late.swap_remove(at)).is_some()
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
                    || self.model.extras().iter().any(|e| e.byte() == setting) =>
            {
                self.changed();
            }
            Event::SettingChanged(_) => {}
        }
    }

    /// A battery report. Its levels have no side until a link event follows, which is asked for.
    fn report(&mut self, battery: Battery, freshness: Freshness) {
        if self.model.is_gaia() {
            // The first level is always the left one's.
            let link = EarbudLink {
                together: true,
                holder: Side::Left,
            };
            self.earbuds = Some(link);
            self.levels = Some(Levels {
                battery,
                freshness,
                under: self.earbuds,
                certain: true,
            });
            self.show_battery();
            return;
        }
        self.levels = Some(Levels {
            battery,
            freshness,
            under: self.earbuds,
            certain: false,
        });
        self.show_battery();
        if self.model.has_events() && !self.queue.contains(&Request::Subscribe) {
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
            Value::OtherCurve => self.other_curve(),
            Value::Features(features) => self.features(features),
            Value::HighestLevel(highest) => self.highest_level(highest),
            Value::HighestGains(gains) => {
                self.highest_gains = Some(gains);
                self.ask(Request::Equalizer);
            }
            Value::Gains(hertz, gains) => self.bands(hertz, gains, freshness),
            Value::Missing => self.missing(request),
            Value::Switch(switch, on) => self.switch(switch, on, freshness),
            Value::Extra { extra, place, last } => self.extra(extra, place, last, freshness),
            Value::Malformed(len) => self.malformed(request, len),
        }
    }

    /// The product id. Only the model's own opens the rest of the session.
    fn product(&mut self, id: u16) {
        if !self.model.products.contains(&id) {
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
        self.confirmed();
    }

    /// The device is what its name says: the questions follow.
    fn confirmed(&mut self) {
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
        if model.has_events() {
            self.ask(Request::Subscribe);
        }
        self.ask_all();
    }

    /// Asks for everything the device has.
    fn ask_all(&mut self) {
        if self.has(Request::Battery) {
            self.ask(Request::Battery);
        }
        if !self.model.is_gaia() {
            self.ask(Request::Firmware);
        }
        self.ask_settings();
    }

    /// The features the device has. Only these are asked for and shown.
    fn features(&mut self, features: Vec<u8>) {
        if self.identity == Identity::Confirmed {
            return;
        }
        self.features = features;
        self.confirmed();
        let model = self.model;
        for extra in model.extras() {
            if !self.has_extra(*extra) {
                self.readings(|j| missing(j, JabraFeature::Extra(*extra)));
            }
        }
        for switch in model.switches() {
            if !self.has(Request::Switch(*switch)) {
                self.readings(|j| missing(j, JabraFeature::Switch(*switch)));
            }
        }
        if !self.has(Request::Level) {
            self.readings(|j| missing(j, JabraFeature::HearThroughLevel));
        }
        if !self.has(Request::Equalizer) {
            self.readings(|j| missing(j, JabraFeature::Equalizer));
        }
        if !self.has(Request::Battery) {
            self.state.send_modify(|s| {
                for part in &mut s.battery {
                    part.reading = Reading::Error(ReadError::NotReported);
                }
            });
        }
        for feature in gaia::REPORTS {
            if self.features.contains(&feature) {
                self.ask(Request::Reports(feature));
            }
        }
    }

    /// The highest `HearThrough` level. This app has the steps for one only.
    fn highest_level(&mut self, highest: u8) {
        if gaia::levels_known(highest) {
            self.ask(Request::Level);
        } else {
            self.readings(|j| missing(j, JabraFeature::HearThroughLevel));
        }
    }

    /// The device does not have what `request` asks for.
    fn missing(&mut self, request: Request) {
        match request {
            Request::Switch(switch) => {
                self.readings(|j| missing(j, JabraFeature::Switch(switch)));
            }
            Request::Extra(extra) => self.readings(|j| missing(j, JabraFeature::Extra(extra))),
            Request::ProductId
            | Request::Features
            | Request::Reports(_)
            | Request::HighestLevel
            | Request::HighestGains
            | Request::Firmware
            | Request::Subscribe
            | Request::Battery
            | Request::Mode
            | Request::Level
            | Request::Equalizer
            | Request::SetSwitch(..)
            | Request::SetExtra { .. }
            | Request::SetMode(_)
            | Request::SetLevel(_)
            | Request::EqualizerOn
            | Request::SetGains(..)
            | Request::SetEqualizer(_)
            | Request::SetCurve(_) => {}
        }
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
        matches!(part, Part::Case | Part::Single) || self.model.names_sides()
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
                    Part::FirstEarbud | Part::SecondEarbud => None,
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
            Request::Features => {
                self.unrecognised("the device sent a list of features that is not valid");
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
            Request::Level | Request::HighestLevel => {
                self.unread(Request::Level, invalid("HearThrough level length"));
            }
            Request::Equalizer | Request::HighestGains => {
                self.unread(Request::Equalizer, invalid("equalizer layout length"));
            }
            Request::Switch(_) | Request::Extra(_) => {
                self.unread(request, invalid("on/off setting length"));
            }
            Request::Subscribe
            | Request::Reports(_)
            | Request::SetSwitch(..)
            | Request::SetExtra { .. }
            | Request::SetMode(_)
            | Request::SetLevel(_)
            | Request::EqualizerOn
            | Request::SetGains(..)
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
