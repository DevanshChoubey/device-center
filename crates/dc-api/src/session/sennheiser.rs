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
//!   batteries and the settings this app reads on it, then its values are read. A model id of no
//!   model we know ends the requests: the batteries of an unknown model cannot be read safely.
//! - The older headphones, and the Momentum 3 and PXC 550s, never say which model they are: the Bluetooth name does, and their own
//!   frames are read as the same messages (`dc_protocol::sennheiser::older` and `nautilus`).
//! - There is no silence check (rule H6): nothing shows that an idle device answers a request.

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Battery, Clock, Freshness, LinkState, PartReading, Percent, ReadError, Reading};
use dc_protocol::sennheiser::frame::Decoder;
use dc_protocol::sennheiser::messages::{
    BadGains, Codec, Gains, Level, MAX_PAIRED, Message, Modes, Origin, Paired, Pick, PowerOff,
    Press, Raw, Reports, Request, Switch, TapAction, decode,
};
use dc_protocol::sennheiser::models::{Body, Feature, ModelId, SennheiserModel};
use dc_protocol::sennheiser::{nautilus, older};
use dc_transport::Link;
use tokio::sync::{mpsc, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod write;

use self::write::Write;
use super::SessionCommand;
use super::reading::first_read_over;
use super::sony_v1::SessionEnd;
use crate::sennheiser::{
    FAMILY_LABEL, SennheiserHost, SennheiserReadings, batteries, batteries_of, class,
    fill_sony_fields, parts, sennheiser_unreadable, settings_support,
};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT};

/// What an invalid noise cancelling value is called.
const NOISE: &str = "noise cancelling setting";
/// What an invalid adaptive value is called.
const ADAPTIVE: &str = "adaptive noise cancelling setting";
/// Why the equalizer is not there on older firmware.
const OLDER_EQUALIZER: &str =
    "this firmware has an older equalizer that device-center does not know";
/// How long an answer may still come after its question went unanswered.
const FORGET: Duration = Duration::from_secs(30);

/// Drives one Sennheiser device over `link` until the link closes or [`SessionCommand::Close`]
/// arrives (or every command sender is dropped). On return every value is stale.
pub(crate) async fn run_sennheiser(
    link: Link,
    clock: Clock,
    named: Option<&'static SennheiserModel>,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        decoder: Wire::of(named),
        clock,
        state,
        commands,
        named,
        model: None,
        queue: VecDeque::new(),
        asked: None,
        answered: None,
        owed: Vec::new(),
        charging: [None; 2],
        paired: Vec::new(),
        paired_count: 0,
        has_equalizer: false,
        write: None,
        initialised: false,
    };
    session.run().instrument(span).await
}

/// The frames of the model.
enum Wire {
    /// Those of the newer headphones and earbuds.
    Newer(Decoder),
    /// The same with other numbers.
    Older(Decoder),
    /// Packets of their own.
    Nautilus(nautilus::Decoder, &'static SennheiserModel),
}

impl Wire {
    fn of(named: Option<&'static SennheiserModel>) -> Self {
        match named {
            None => Self::Newer(Decoder::new()),
            Some(model) if model.is_nautilus() => Self::Nautilus(nautilus::Decoder::new(), model),
            Some(_) => Self::Older(Decoder::new()),
        }
    }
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
    decoder: Wire,
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// The model, where the name says it because the device never does.
    named: Option<&'static SennheiserModel>,
    /// The model, once the device has said.
    model: Option<&'static SennheiserModel>,
    /// Requests waiting to be sent.
    queue: VecDeque<Request>,
    /// The request in flight.
    asked: Option<Asked>,
    /// The last request that got its answer. Eight questions about taps share one command.
    answered: Option<Request>,
    /// The command and time of each question that went unanswered.
    owed: Vec<(u16, Instant)>,
    /// Whether the left and right earbud charge, as last reported.
    charging: [Option<bool>; 2],
    /// The paired devices read so far; shown once all [`Self::paired_count`] are in.
    paired: Vec<SennheiserHost>,
    paired_count: u8,
    /// The device said that it has the equalizer this app knows ([`SennheiserModel::asks_for_equalizer`]).
    has_equalizer: bool,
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
            if self.asked.is_none() && self.queue.is_empty() {
                self.no_curve();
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

    /// Link up: values of an earlier link are stale, and what failed then is not read yet.
    fn start(&mut self) {
        let now = self.clock.now();
        self.state.send_modify(|s| {
            s.link = LinkState::Connected { since: now };
            s.awaiting_first_read = true;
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
                for switch in Switch::ALL {
                    not_read_yet(h.switch_mut(switch));
                }
                not_read_yet(&mut h.transparency_level);
                not_read_yet(&mut h.auto_power_off);
                not_read_yet(&mut h.sidetone);
                not_read_yet(&mut h.sound_mode);
                not_read_yet(&mut h.equalizer);
                not_read_yet(&mut h.paired_devices);
                not_read_yet(&mut h.voice_prompts);
                not_read_yet(&mut h.tap_sensitivity);
                not_read_yet(&mut h.codec);
                h.taps.values_mut().for_each(not_read_yet);
                h.picks.values_mut().for_each(not_read_yet);
            }
        });
        match self.named {
            Some(model) => self.identify(model),
            None => self.queue.push_back(Request::ModelId),
        }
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
        let bytes = match &self.decoder {
            Wire::Newer(_) => request.encode(),
            Wire::Older(_) => older::encode(request),
            Wire::Nautilus(_, model) => nautilus::encode(model, request),
        };
        match bytes {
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
        let mut out = Vec::new();
        if model.has_battery() {
            out.push(Request::Battery);
        }
        if model.body == Body::Earbuds {
            out.push(Request::Charging);
        }
        // First, because it says whether noise cancelling is heard at all.
        if model.transparency_wins() {
            out.push(Request::Switch(Switch::Transparency));
        }
        out.extend(model.readable.iter().filter_map(|f| match f {
            Feature::NoiseCancelling => Some(Request::NoiseCancelling),
            // The same question as adaptive.
            Feature::AntiWind if model.reads(Feature::Adaptive) => None,
            Feature::Adaptive | Feature::AntiWind => Some(Request::Modes),
            Feature::Switch(_)
            | Feature::TransparencyLevel(_)
            | Feature::PowerOff
            | Feature::Sidetone
            | Feature::SoundMode
            | Feature::Equalizer
            | Feature::PairedDevices
            | Feature::Prompts
            | Feature::TapSensitivity
            | Feature::Codec
            | Feature::Pick(_)
            | Feature::Press(_) => None,
        }));
        out
    }

    /// The other values it has, read after those.
    fn more_reads(model: &SennheiserModel) -> impl Iterator<Item = Request> {
        let taps = Press::ALL
            .into_iter()
            .filter(|p| model.reads(Feature::Press(*p)));
        let settings = model.readable.iter().filter_map(|f| match f {
            Feature::NoiseCancelling | Feature::Adaptive | Feature::AntiWind => None,
            Feature::Switch(Switch::Transparency) if model.transparency_wins() => None,
            // Asked for once the device says how its equalizer is built.
            Feature::Switch(Switch::BassBoost) if model.asks_for_equalizer() => None,
            Feature::Equalizer if model.asks_for_equalizer() => Some(Request::EqConfig),
            Feature::Switch(switch) => Some(Request::Switch(*switch)),
            Feature::TransparencyLevel(dial) => Some(Request::Dial(*dial)),
            Feature::PowerOff => Some(Request::PowerOff),
            Feature::Sidetone => Some(Request::Sidetone),
            Feature::SoundMode => Some(Request::SoundMode),
            // On the others the device tells it once its reports are asked for.
            Feature::Equalizer => (!model.eq_by_report).then_some(Request::Equalizer),
            Feature::PairedDevices => Some(Request::PairedCount),
            Feature::Prompts => Some(Request::Prompts),
            Feature::TapSensitivity => Some(Request::TapSensitivity),
            Feature::Codec => Some(Request::Codec),
            Feature::Press(press) => Some(Request::Press(*press)),
            Feature::Pick(pick) => Some(Request::Pick(*pick)),
        });
        settings.chain(taps.map(Request::Press))
    }

    /// The reports it is asked for after the batteries' (and noise control's on a model with
    /// [`SennheiserModel::noise_control`]).
    fn more_reports(model: &SennheiserModel) -> impl Iterator<Item = Request> {
        let noise = !model.noise_control && model.reads(Feature::NoiseCancelling);
        let transparency = model.reads(Feature::Switch(Switch::Transparency));
        let equalizer = !model.asks_for_equalizer()
            && (model.reads(Feature::Equalizer) || model.reads(Feature::Switch(Switch::BassBoost)));
        [
            (noise, Reports::NoiseControl),
            (transparency, Reports::Transparency),
            (equalizer, Reports::Equalizer),
        ]
        .into_iter()
        .filter_map(|(has, reports)| has.then_some(Request::Subscribe(reports)))
    }

    /// Whether the model has `feature`. Nothing else the device sends reaches the snapshot.
    fn reads_feature(&self, feature: Feature) -> bool {
        self.model.is_some_and(|m| m.reads(feature))
    }

    fn refresh(&mut self) {
        match self.model {
            Some(model) => {
                for request in Self::reads(model)
                    .into_iter()
                    .chain(Self::more_reads(model))
                {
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
            self.doubt_the_next(Some(asked.request));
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
                s.sennheiser = Some(Box::new(SennheiserReadings::for_model(
                    None,
                    &ReadError::NoReply,
                )));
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
            Request::Switch(switch) => self.readings(|h| no_reply(h.switch_mut(switch))),
            Request::Dial(_) => self.readings(|h| no_reply(&mut h.transparency_level)),
            Request::PowerOff => self.readings(|h| no_reply(&mut h.auto_power_off)),
            Request::Sidetone => self.readings(|h| no_reply(&mut h.sidetone)),
            Request::SoundMode => self.readings(|h| no_reply(&mut h.sound_mode)),
            Request::Equalizer => self.readings(|h| no_reply(&mut h.equalizer)),
            Request::PairedCount | Request::Paired(_) => {
                self.readings(|h| no_reply(&mut h.paired_devices));
            }
            Request::EqConfig => self.readings(|h| {
                no_reply(&mut h.equalizer);
                no_reply(&mut h.bass_boost);
            }),
            Request::Prompts => self.readings(|h| no_reply(&mut h.voice_prompts)),
            Request::TapSensitivity => self.readings(|h| no_reply(&mut h.tap_sensitivity)),
            Request::Codec => self.readings(|h| no_reply(&mut h.codec)),
            Request::Press(press) => self.readings(|h| {
                if let Some(reading) = h.taps.get_mut(&press) {
                    no_reply(reading);
                }
            }),
            Request::Pick(pick) => self.readings(|h| no_reply(h.pick_mut(pick))),
            // Charging is left unknown; a subscription is not a value.
            Request::Charging
            | Request::Subscribe(_)
            | Request::SetNoiseCancelling(_)
            | Request::SetAdaptive(_)
            | Request::SetAntiWind(_)
            | Request::SetSwitch(..)
            | Request::SetDial(..)
            | Request::SetPowerOff(_)
            | Request::SetSidetone(_)
            | Request::SetSoundMode(_)
            | Request::SetPrompts(_)
            | Request::SetTapSensitivity(_)
            | Request::SetPress(..)
            | Request::SetPick(..)
            | Request::SetBand { .. } => {}
        }
    }

    /// After a change whose answers look like those to the question for it, the next answer to that question may still be about the
    /// change.
    fn doubt_the_next(&mut self, change: Option<Request>) {
        if let (Wire::Nautilus(..), Some(Request::SetSwitch(Switch::SmartPause, _))) =
            (&self.decoder, change)
        {
            let question = Request::Switch(Switch::SmartPause).command();
            self.owed.push((question, Instant::now()));
        }
    }

    /// An answer without a number of its own that may be to an earlier question or change, while the same question is in flight: it is
    /// dropped, and the question goes out once more. Returns whether it was one.
    fn dropped_as_late(&mut self, question: u16, fit: Fit) -> bool {
        if fit != Fit::Late || !matches!(self.decoder, Wire::Nautilus(..)) {
            return false;
        }
        if let Some(asked) = self.asked.take_if(|a| a.request.command() == question) {
            self.ask_once_more(asked.request);
            return true;
        }
        // Nothing is asked, so it may be the number behind the change.
        question == Request::Switch(Switch::SmartPause).command()
    }

    /// How an answer to `command` relates to what was asked.
    fn fit(&mut self, command: u16) -> Fit {
        self.owed.retain(|(_, at)| at.elapsed() < FORGET);
        if let Some(i) = self.owed.iter().position(|(c, _)| *c == command) {
            self.owed.remove(i);
            return Fit::Late;
        }
        if let Some(asked) = self.asked.take_if(|a| a.request.command() == command) {
            self.answered = Some(asked.request);
            return Fit::Current;
        }
        // An answer nobody is waiting for is taken like a late one.
        Fit::Late
    }

    fn receive(&mut self, bytes: &[u8]) {
        match &mut self.decoder {
            Wire::Newer(decoder) => {
                for frame in decoder.push(bytes) {
                    self.message(decode(&frame), frame.command & !0x0180);
                }
            }
            Wire::Older(decoder) => {
                for frame in decoder.push(bytes) {
                    let (message, question) =
                        older::answer(&frame).unwrap_or((Message::Other, frame.command));
                    self.message(message, question);
                }
            }
            Wire::Nautilus(decoder, model) => {
                let model = *model;
                for body in decoder.push(bytes) {
                    let asked = self.asked.map(|a| a.request);
                    let (message, question) =
                        nautilus::answer(model, asked, &body).unwrap_or((Message::Other, 0));
                    self.message(message, question);
                }
            }
        }
    }

    /// What a frame says, and the number of the question it is about.
    fn message(&mut self, message: Message, question: u16) {
        let fit = match &message {
            Message::Other => {
                // Never the payload.
                debug!(command = question, "ignored");
                return;
            }
            Message::Failed(command) | Message::Acknowledged(command) => self.fit(*command),
            Message::Battery(Origin::Report, _)
            | Message::Charging(Origin::Report, _)
            | Message::NoiseCancelling(Origin::Report, _)
            | Message::Modes(Origin::Report, _)
            | Message::Switch(Origin::Report, ..)
            | Message::Dial(Origin::Report, ..)
            | Message::Sidetone(Origin::Report, _)
            | Message::SoundMode(Origin::Report, _)
            | Message::Codec(Origin::Report, _)
            | Message::Equalizer(Origin::Report, _) => Fit::Report,
            Message::ModelId(_)
            | Message::Subscribed
            | Message::Battery(Origin::Answer, _)
            | Message::Charging(Origin::Answer, _)
            | Message::NoiseCancelling(Origin::Answer, _)
            | Message::Modes(Origin::Answer, _)
            | Message::Switch(Origin::Answer, ..)
            | Message::Dial(Origin::Answer, ..)
            | Message::Sidetone(Origin::Answer, _)
            | Message::SoundMode(Origin::Answer, _)
            | Message::Equalizer(Origin::Answer, _)
            | Message::Codec(Origin::Answer, _)
            | Message::EqConfig(_)
            | Message::Prompts(_)
            | Message::TapSensitivity(_)
            | Message::Press(..)
            | Message::Pick(..)
            | Message::PowerOff(_)
            | Message::PairedCount(_)
            | Message::Paired(_) => self.fit(question),
        };
        self.initialised = true;
        if !self.dropped_as_late(question, fit) {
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
            Message::NoiseCancelling(_, on) => self.value(
                Feature::NoiseCancelling,
                |h| &mut h.noise_cancelling,
                flag(on, NOISE),
                fit,
                freshness,
            ),
            Message::Switch(_, switch, on) => self.switch(switch, on, fit, freshness),
            Message::Dial(_, dial, level) => self.value(
                Feature::TransparencyLevel(dial),
                |h| &mut h.transparency_level,
                level.map_err(|raw| invalid("transparency level", u32::from(raw))),
                fit,
                freshness,
            ),
            Message::PowerOff(after) => self.power_off(after, fit, freshness),
            Message::Sidetone(_, level) => self.sidetone(level, fit, freshness),
            Message::SoundMode(_, mode) => self.value(
                Feature::SoundMode,
                |h| &mut h.sound_mode,
                mode.map_err(|raw| invalid("sound mode", u32::from(raw))),
                fit,
                freshness,
            ),
            Message::Equalizer(_, gains) => self.equalizer(gains, fit, freshness),
            Message::EqConfig(bands) => self.equalizer_built(bands),
            Message::Prompts(prompts) => self.value(
                Feature::Prompts,
                |h| &mut h.voice_prompts,
                prompts.map_err(|raw| invalid("voice prompts", u32::from(raw))),
                fit,
                freshness,
            ),
            Message::TapSensitivity(tap) => self.value(
                Feature::TapSensitivity,
                |h| &mut h.tap_sensitivity,
                tap.map_err(|raw| invalid("tap sensitivity", u32::from(raw))),
                fit,
                freshness,
            ),
            Message::Press(press, action) => self.press(press, action, fit, freshness),
            Message::Pick(pick, place) => self.pick(pick, place, fit, freshness),
            Message::Codec(_, codec) => self.codec(codec, freshness),
            Message::PairedCount(count) => self.paired_count(count, freshness),
            Message::Paired(paired) => self.paired(paired, freshness),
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
            // A model id that came late is still followed by the reads, so what had no reply is
            // awaited again.
            let late = !std::mem::replace(&mut s.awaiting_first_read, true);
            if !late && crate::sennheiser::model_of(s).is_some_and(|m| std::ptr::eq(m, model)) {
                return;
            }
            s.model = Some(model.name);
            s.class = class(Some(model));
            fill_sony_fields(s);
            s.parts = parts(Some(model));
            s.battery = batteries_of(Some(model), &ReadError::NotReadYet);
            s.sennheiser = Some(Box::new(SennheiserReadings::for_model(
                Some(model),
                &ReadError::NotReadYet,
            )));
        });
        // Those known by their name send no reports.
        if self.named.is_none() {
            self.queue.push_back(Request::Subscribe(Reports::Battery));
        }
        if model.noise_control {
            self.queue
                .push_back(Request::Subscribe(Reports::NoiseControl));
        }
        self.queue.extend(Self::reads(model));
        self.queue.extend(Self::more_reports(model));
        self.queue.extend(Self::more_reads(model));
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
            s.sennheiser = Some(Box::new(SennheiserReadings::unsupported(reason)));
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

    /// The noise control modes.
    fn modes(&mut self, modes: Result<Modes, usize>, fit: Fit, freshness: Freshness) {
        let (adaptive, wind) = (
            self.reads_feature(Feature::Adaptive),
            self.reads_feature(Feature::AntiWind),
        );
        let modes = match modes {
            Ok(modes) => modes,
            Err(len) => {
                let raw = u32::try_from(len).unwrap_or(u32::MAX);
                let why = invalid("noise control modes length", raw);
                self.readings(|h| {
                    if adaptive {
                        h.adaptive = Reading::Error(why.clone());
                    }
                    if wind {
                        h.anti_wind = Reading::Error(why);
                    }
                });
                return;
            }
        };
        // A report may carry only what changed; an answer that leaves a pair out did not report it.
        let answer = fit != Fit::Report;
        match modes.anti_wind {
            Some(value) => self.value(
                Feature::AntiWind,
                |h| &mut h.anti_wind,
                value.map_err(|raw| invalid("anti-wind setting", u32::from(raw))),
                fit,
                freshness,
            ),
            None if answer && wind && !self.left_out(Feature::AntiWind, fit) => {
                self.readings(|h| h.anti_wind = Reading::Error(ReadError::NotReported));
            }
            None => {}
        }
        match modes.adaptive {
            Some(on) => self.value(
                Feature::Adaptive,
                |h| &mut h.adaptive,
                flag(on, ADAPTIVE),
                fit,
                freshness,
            ),
            None if answer && adaptive && !self.left_out(Feature::Adaptive, fit) => {
                self.readings(|h| h.adaptive = Reading::Error(ReadError::NotReported));
            }
            None => {}
        }
    }

    fn switch(&mut self, switch: Switch, on: Raw<bool>, fit: Fit, freshness: Freshness) {
        self.value(
            Feature::Switch(switch),
            |h| h.switch_mut(switch),
            flag(on, switch.name()),
            fit,
            freshness,
        );
        // These models have two separate switches, and a change of transparency is not reported as
        // a change of noise cancelling.
        if switch == Switch::Transparency
            && fit == Fit::Report
            && self.model.is_some_and(SennheiserModel::transparency_wins)
        {
            self.ask(Request::NoiseCancelling);
        }
    }

    fn power_off(&mut self, after: Result<PowerOff, u16>, fit: Fit, freshness: Freshness) {
        self.value(
            Feature::PowerOff,
            |h| &mut h.auto_power_off,
            after.map_err(|raw| invalid("auto power off time", u32::from(raw))),
            fit,
            freshness,
        );
    }

    fn sidetone(&mut self, level: Raw<u8>, fit: Fit, freshness: Freshness) {
        let highest = self.model.map_or(0, |m| m.sidetone_max);
        let level = level.and_then(|v| if v <= highest { Ok(v) } else { Err(v) });
        self.value(
            Feature::Sidetone,
            |h| &mut h.sidetone,
            level.map_err(|raw| invalid("sidetone level", u32::from(raw))),
            fit,
            freshness,
        );
    }

    fn equalizer(&mut self, gains: Result<Gains, BadGains>, fit: Fit, freshness: Freshness) {
        if self.model.is_some_and(SennheiserModel::asks_for_equalizer) && !self.has_equalizer {
            return;
        }
        let bands = self.model.map_or(0, |m| m.eq_bands);
        let gains = gains.and_then(|gains| {
            if gains.len() == bands {
                Ok(gains)
            } else {
                Err(BadGains::Bands(gains.len()))
            }
        });
        self.value(
            Feature::Equalizer,
            |h| &mut h.equalizer,
            gains.map_err(|bad| match bad {
                BadGains::Bands(n) => invalid(
                    "number of equalizer bands",
                    u32::try_from(n).unwrap_or(u32::MAX),
                ),
                BadGains::Gain(gain) => invalid("equalizer gain", u32::from(gain.to_be_bytes()[0])),
            }),
            fit,
            freshness,
        );
    }

    /// The device said how its equalizer is built. One this app knows is read: its curve comes with the reports.
    fn equalizer_built(&mut self, bands: Option<usize>) {
        let Some(model) = self.model.filter(|m| m.asks_for_equalizer()) else {
            return;
        };
        if bands != Some(model.eq_bands) {
            self.older_equalizer();
            return;
        }
        self.has_equalizer = true;
        self.ask(Request::Subscribe(Reports::Equalizer));
        self.ask(Request::Switch(Switch::BassBoost));
    }

    /// The firmware has an equalizer this app does not know, so nothing of it is read or changed.
    fn older_equalizer(&mut self) {
        self.has_equalizer = false;
        self.readings(|h| {
            h.equalizer = Reading::Unsupported {
                reason: OLDER_EQUALIZER.to_owned(),
            };
            h.bass_boost = Reading::Unsupported {
                reason: OLDER_EQUALIZER.to_owned(),
            };
        });
    }

    fn press(&mut self, press: Press, action: Raw<TapAction>, fit: Fit, freshness: Freshness) {
        self.value(
            Feature::Press(press),
            |h| h.tap_mut(press),
            action.map_err(|raw| invalid("tap function", u32::from(raw))),
            fit,
            freshness,
        );
    }

    fn pick(&mut self, pick: Pick, place: Result<u8, u16>, fit: Fit, freshness: Freshness) {
        self.value(
            Feature::Pick(pick),
            |h| h.pick_mut(pick),
            place.map_err(|raw| invalid(pick.name(), u32::from(raw))),
            fit,
            freshness,
        );
    }

    fn codec(&self, codec: Raw<Codec>, freshness: Freshness) {
        if self.reads_feature(Feature::Codec) {
            self.readings(|h| {
                h.codec = match codec {
                    Ok(value) => Reading::Value { value, freshness },
                    Err(raw) => Reading::Error(invalid("codec", u32::from(raw))),
                };
            });
        }
    }

    /// Everything was asked and the curve that the device tells by itself has not come.
    fn no_curve(&mut self) {
        let missing = self.model.is_some_and(|m| m.eq_by_report)
            && self
                .state
                .borrow()
                .sennheiser
                .as_ref()
                .is_some_and(|h| matches!(h.equalizer, Reading::Error(ReadError::NotReadYet)));
        if missing {
            self.readings(|h| h.equalizer = Reading::Error(ReadError::NoReply));
        }
    }

    /// How many paired devices there are: each is asked for in turn.
    fn paired_count(&mut self, count: u16, freshness: Freshness) {
        if !self.reads_feature(Feature::PairedDevices) {
            return;
        }
        self.paired.clear();
        self.paired_count = 0;
        let reading = match u8::try_from(count) {
            Ok(0) => Reading::Value {
                value: Vec::new(),
                freshness,
            },
            Ok(count) if count <= MAX_PAIRED => {
                self.paired_count = count;
                self.ask(Request::Paired(0));
                return;
            }
            Ok(_) | Err(_) => Reading::Error(invalid("number of paired devices", u32::from(count))),
        };
        self.readings(|h| h.paired_devices = reading);
    }

    /// One paired device. The list is shown once it is whole.
    fn paired(&mut self, paired: Result<Paired, usize>, freshness: Freshness) {
        let next = u8::try_from(self.paired.len()).unwrap_or(u8::MAX);
        if next >= self.paired_count {
            return;
        }
        let reading = match paired {
            // A late answer about another one.
            Ok(p) if p.index != next => return,
            Ok(p) => {
                self.paired.push(SennheiserHost {
                    name: p.name,
                    connected: p.connected,
                });
                let next = next.saturating_add(1);
                if next < self.paired_count {
                    self.ask(Request::Paired(next));
                    return;
                }
                Reading::Value {
                    value: std::mem::take(&mut self.paired),
                    freshness,
                }
            }
            Err(len) => Reading::Error(invalid(
                "paired device length",
                u32::try_from(len).unwrap_or(u32::MAX),
            )),
        };
        self.paired.clear();
        self.paired_count = 0;
        self.readings(|h| h.paired_devices = reading);
    }

    /// Changes the readings.
    fn readings(&self, change: impl FnOnce(&mut SennheiserReadings)) {
        self.state.send_modify(|s| {
            if let Some(h) = s.sennheiser.as_mut() {
                change(h);
                if let Some(model) = self.model {
                    h.hide_unproven(model);
                }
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

const fn invalid(what: &'static str, raw: u32) -> ReadError {
    ReadError::InvalidValue { what, raw }
}

/// An on or off value the device reported.
fn flag(on: Raw<bool>, what: &'static str) -> Result<bool, ReadError> {
    on.map_err(|raw| invalid(what, u32::from(raw)))
}

fn reading(level: Level, charging: Option<bool>, freshness: Freshness) -> Reading<Battery> {
    let invalid = |raw: u8| Reading::Error(invalid("battery level", u32::from(raw)));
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
