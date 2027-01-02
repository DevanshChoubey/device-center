//! The Huawei and Honor session. `docs/huawei-id-audit.md` names the evidence.
//!
//! - At connect the model number with the firmware version, and the batteries, are asked for. The
//!   Bluetooth name decided the model, and a user can change that name, so the settings are asked
//!   for only once the earbuds report a model number of the same model. Another number makes every
//!   setting `Unsupported`; none within 5 s makes them `NoReply`.
//! - The earbuds send the batteries, noise control and which earbud is worn on their own when they
//!   change, so those are `Live`; the rest answers our request and is a `Snapshot`. A refresh asks
//!   for all of it again.
//! - A change is confirmed only by a report of the value asked for, within 5 s. The answer to a
//!   change carries the same number whether the earbuds made it or not, so it only makes the
//!   session ask for the value, once. One change is in flight at a time.
//! - A gesture of a Huawei model is asked for once more right before its change, and nothing is sent when the
//!   answer has no such gesture or a value this app could not put back (`gestures`).
//! - Which earbud is worn is only ever sent when it changes, so until then it is `NotReported`.
//! - There is no silence check (rule H6): nobody showed that idle earbuds answer.

mod gestures;
mod honor;
mod values;

use std::convert::Infallible;
use std::future::pending;

use dc_core::{Clock, Freshness, LinkState, Part, ReadError, Reading, WriteState};
use dc_protocol::huawei::frame::{Decoder, Frame};
use dc_protocol::huawei::gestures::Row;
use dc_protocol::huawei::guard::{Refusal, encode};
use dc_protocol::huawei::messages::{
    AI_AWARENESS_SET, AWARENESS_TIME_SET, Batteries, DOUBLE_TAP_SET, EQ_SET, HOLD_MODES_SET,
    HOLD_SET, LATENCY, Message, NOISE_SET, Request, TOUCH_SET, WEAR_SET, decode,
};
use dc_protocol::huawei::models::{OTHER_MODEL, row};
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

use super::SessionCommand;
use super::reading::{asked_again, first_read_over};
use super::sony_v1::SessionEnd;
use crate::huawei::{
    EqPreset, Feature, HuaweiModel, HuaweiReadings, HuaweiSetting, NoiseMode, STRENGTH_UNKNOWN,
    Slot, either, gesture_no_way_back, huawei_unreadable, keeps_level, oldest_form, repeats_level,
    sends_strength,
};
use crate::saved_curves::Curves;
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT, Setting, WriteOutcome};
use gestures::slot_of;
use values::{
    Heard, NOT_SAID, ONLY_CANCELLING, all_read, battery, expire, invalid, not_read_yet,
    other_model, own, refused, report, silent, start, start_and_ask, words,
};

/// Why a preset the model's row has is refused.
const NOT_OFFERED: &str = "these earbuds do not offer this equalizer preset";

/// Drives one Huawei or Honor device over `link` until the link closes or
/// [`SessionCommand::Close`] arrives (or every command sender is dropped). On return every value is
/// stale.
pub(crate) async fn run_huawei(
    link: Link,
    clock: Clock,
    model: &'static HuaweiModel,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    kept: Curves,
) -> SessionEnd {
    let device = state.borrow().id;
    // What noise cancelling last said on an earlier link: sent with a change, and never shown.
    let cancelling = sends_strength(model)
        .then(|| kept.strength(device))
        .flatten();
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        clock,
        model,
        newer: false,
        state,
        commands,
        decoder: Decoder::new(),
        identity: Identity::Unknown,
        wait_until: None,
        level: None,
        cancelling,
        kept,
        offered: Vec::new(),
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

/// What the earbuds said about being the model their name says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Identity {
    /// Nothing yet.
    Unknown,
    /// They reported a number of the model.
    Same,
    /// They reported another number.
    Other,
}

/// The change in flight.
#[derive(Debug)]
struct Write {
    setting: HuaweiSetting,
    /// When it is given up.
    due: Instant,
    /// The value was asked for after the device's answer to the change.
    asked: bool,
    /// A gesture is asked for once more before its change is sent: the bytes that wait for the answer.
    before: Option<Vec<u8>>,
    /// The press and hold that is asked for even before that, for a change of its noise modes.
    hold: Option<Slot>,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    clock: Clock,
    model: &'static HuaweiModel,
    /// The earbuds answered the newer question for the noise control, on a model that may answer either way.
    newer: bool,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    decoder: Decoder,
    identity: Identity,
    /// What has not come by this time had no reply.
    wait_until: Option<Instant>,
    /// Where what is known of a device is kept.
    kept: Curves,
    /// The level byte last reported, in any mode.
    level: Option<u8>,
    /// The level byte last reported while noise cancelling was on.
    cancelling: Option<u8>,
    /// The numbers of the equalizer presets the earbuds offer.
    offered: Vec<u8>,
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
        self.send(Request::Info).await?;
        self.send(Request::Battery).await?;
        self.wait();
        loop {
            let due = [self.wait_until, self.write.as_ref().map(|w| w.due)];
            tokio::select! {
                bytes = self.rx.recv() => self.receive(&bytes.ok_or(Stop::LinkLost)?).await?,
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply).await?,
                    Some(SessionCommand::Refresh) => {
                        self.send(Request::Battery).await?;
                        if self.identity == Identity::Same {
                            self.ask_settings().await?;
                        } else {
                            self.send(Request::Info).await?;
                        }
                    }
                    Some(SessionCommand::Allow(tried)) => self.allow(tried).await?,
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due.into_iter().flatten().min()) => self.timer().await?,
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
            if s.huawei.is_none() {
                huawei_unreadable(s, model, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading, None);
            }
            not_read_yet(&mut s.firmware, None);
            if let Some(h) = s.huawei.as_mut() {
                let lacks = |feature| model.lacks(feature);
                honor::start(&mut h.honor, model);
                not_read_yet(&mut h.noise_control, lacks(Feature::NoiseControl));
                not_read_yet(&mut h.cancelling_level, lacks(Feature::CancellingLevel));
                for ear in &mut h.in_ear {
                    not_read_yet(&mut ear.reading, lacks(Feature::InEar));
                }
                not_read_yet(&mut h.wear_detection, lacks(Feature::WearDetection));
                not_read_yet(&mut h.low_latency, lacks(Feature::LowLatency));
                not_read_yet(&mut h.touch_controls, lacks(Feature::TouchControls));
                not_read_yet(&mut h.eq_preset, lacks(Feature::Equalizer));
                for one in &mut h.gestures {
                    not_read_yet(&mut one.reading, None);
                }
            }
        });
    }

    fn wait(&mut self) {
        self.wait_until = Some(after_reply_wait());
    }

    async fn send(&self, request: Request) -> Result<(), Stop> {
        match encode(self.model, request) {
            Ok(bytes) => self.tx.send(bytes).await.map_err(|_| Stop::LinkLost),
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(())
            }
        }
    }

    /// Asks for every setting the model has.
    async fn ask_settings(&self) -> Result<(), Stop> {
        for (feature, request) in [
            (Feature::NoiseControl, Request::Noise),
            (Feature::WearDetection, Request::WearDetection),
            (Feature::LowLatency, Request::LowLatency),
            (Feature::TouchControls, Request::TouchControls),
            (Feature::Equalizer, Request::Equalizer),
            (Feature::AiAwareness, Request::AiAwareness),
            (Feature::AwarenessTime, Request::AwarenessTime),
            (Feature::DoubleTap, Request::DoubleTap),
            (Feature::Hold, Request::Hold),
            (Feature::HoldModes, Request::HoldModes),
        ] {
            if self.model.lacks(feature).is_none() {
                // Asked the newer way first, where either may answer.
                if request == Request::Noise && either(self.model) {
                    self.send(Request::NoiseNewer).await?;
                }
                self.send(request).await?;
            }
        }
        for ask in self.model.gestures().map_or_else(Vec::new, Row::asks) {
            self.send(Request::Gesture(ask)).await?;
        }
        Ok(())
    }

    /// Uses the other row of the model, if it has one. The two differ in the equalizer alone.
    async fn allow(&mut self, tried: bool) -> Result<(), Stop> {
        let Some(model) = row(self.model.name, tried) else {
            return Ok(());
        };
        self.model = model;
        self.readings(|h| match model.lacks(Feature::Equalizer) {
            Some(reason) => {
                h.eq_preset = Reading::Unsupported {
                    reason: reason.to_owned(),
                };
            }
            None => not_read_yet(&mut h.eq_preset, None),
        });
        if self.identity == Identity::Same {
            self.wait();
            self.ask_settings().await?;
        }
        Ok(())
    }

    async fn timer(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        if self.wait_until.is_some_and(|at| at <= now) {
            self.wait_until = None;
            self.state.send_modify(|s| {
                s.awaiting_first_read = false;
                for part in &mut s.battery {
                    silent(&mut part.reading, ReadError::NoReply);
                }
                silent(&mut s.firmware, ReadError::NoReply);
                if let Some(h) = s.huawei.as_mut() {
                    silent(&mut h.noise_control, ReadError::NoReply);
                    silent(&mut h.cancelling_level, ReadError::NoReply);
                    for ear in &mut h.in_ear {
                        silent(&mut ear.reading, ReadError::NotReported);
                    }
                    silent(&mut h.wear_detection, ReadError::NoReply);
                    silent(&mut h.low_latency, ReadError::NoReply);
                    silent(&mut h.touch_controls, ReadError::NoReply);
                    silent(&mut h.eq_preset, ReadError::NoReply);
                    honor::no_reply(&mut h.honor);
                    for one in &mut h.gestures {
                        silent(&mut one.reading, ReadError::NoReply);
                    }
                }
            });
        }
        if self.write.as_ref().is_some_and(|w| w.due <= now) && !self.ask_unanswered().await? {
            self.not_confirmed();
        }
        Ok(())
    }

    async fn receive(&mut self, bytes: &[u8]) -> Result<(), Stop> {
        for frame in self.decoder.push(bytes) {
            self.frame(&frame).await?;
        }
        if self.wait_until.is_some() && all_read(&self.state.borrow()) {
            // Which earbud is worn was never asked for.
            self.readings(|h| {
                for ear in &mut h.in_ear {
                    silent(&mut ear.reading, ReadError::NotReported);
                }
            });
            self.wait_until = None;
            first_read_over(&self.state);
        }
        Ok(())
    }

    async fn frame(&mut self, frame: &Frame) -> Result<(), Stop> {
        if self.identity == Identity::Same
            && let Some((ask, said)) = self.model.gestures().and_then(|row| row.read(frame))
        {
            self.initialised = true;
            return self.gestures(ask, said).await;
        }
        // Only the command is logged: the info reply carries serial numbers.
        debug!(command = frame.command, "frame");
        let message = decode(frame);
        if let Message::Other(_) = message {
            return Ok(());
        }
        self.initialised = true;
        let now = self.clock.now();
        let live = Freshness::Live { received_at: now };
        let read = Freshness::Snapshot { read_at: now };
        match message {
            Message::Info {
                firmware,
                model,
                code,
            } => self.info(firmware, model, code, read).await?,
            Message::Batteries(batteries) => self.batteries(batteries, live),
            Message::Answer(command) => self.answer(command).await?,
            // Until the model number is known these bytes may mean something else.
            Message::Noise { .. }
            | Message::NoiseOld { .. }
            | Message::NoiseChanged
            | Message::InEar { .. }
            | Message::WearDetection(_)
            | Message::LowLatency(_)
            | Message::TouchControls(_)
            | Message::Equalizer { .. }
            | Message::AiAwareness(_)
            | Message::AwarenessTime(_)
            | Message::DoubleTap { .. }
            | Message::Hold { .. }
            | Message::HoldModes { .. }
                if self.identity != Identity::Same => {}
            Message::Noise { mode, level } => {
                self.newer = either(self.model);
                self.noise(mode, level, live);
                self.send_held_mode().await?;
            }
            Message::NoiseOld { mode } => {
                self.noise(mode, 0, live);
                self.send_held_mode().await?;
            }
            Message::NoiseChanged => self.noise_changed().await?,
            Message::InEar { left, right } => self.in_ear(left, right, live),
            Message::WearDetection(byte) => {
                self.switch(Feature::WearDetection, "wearing detection", byte, read);
            }
            Message::LowLatency(byte) => {
                self.switch(Feature::LowLatency, "low latency", byte, read);
            }
            Message::TouchControls(byte) => {
                self.switch(Feature::TouchControls, "touch controls", byte, read);
            }
            Message::Equalizer { current, offered } => self.equalizer(current, offered, read),
            Message::AiAwareness(byte) => self.ai_awareness(byte, read),
            Message::AwarenessTime(byte) => self.awareness_time(byte, read),
            Message::DoubleTap {
                left,
                right,
                offered,
            } => self.double_tap([left, right], offered, read),
            Message::Hold { left, right } => self.hold(left, right, read),
            Message::HoldModes { left, right } => self.hold_modes(left, right, read),
            Message::Other(_) => {}
        }
        Ok(())
    }

    /// The firmware version, and the model number that opens the settings.
    async fn info(
        &mut self,
        firmware: Option<String>,
        number: Option<String>,
        code: Option<String>,
        freshness: Freshness,
    ) -> Result<(), Stop> {
        self.state.send_modify(|s| {
            s.firmware = firmware.map_or(Reading::Error(ReadError::NotReported), |value| {
                Reading::Value { value, freshness }
            });
        });
        let Some(same) = says_same(self.model, number.as_deref(), code.as_deref()) else {
            return Ok(());
        };
        if same {
            if self.identity != Identity::Same {
                self.identity = Identity::Same;
                self.wait();
                self.state.send_modify(|s| {
                    // A number that came late is still followed by the questions.
                    s.awaiting_first_read = true;
                    if let Some(h) = s.huawei.as_mut() {
                        asked_again(&mut h.noise_control);
                        asked_again(&mut h.cancelling_level);
                        asked_again(&mut h.wear_detection);
                        asked_again(&mut h.low_latency);
                        asked_again(&mut h.touch_controls);
                        asked_again(&mut h.eq_preset);
                        honor::asked_again(&mut h.honor);
                        for one in &mut h.gestures {
                            asked_again(&mut one.reading);
                        }
                    }
                });
                self.ask_settings().await?;
            }
        } else {
            self.identity = Identity::Other;
            let model = self.model;
            self.readings(|h| other_model(h, model));
        }
        Ok(())
    }

    /// The batteries; a part at 0 is not there.
    fn batteries(&self, b: Batteries, freshness: Freshness) {
        let charging = b
            .charging
            .filter(|_| self.model.charging && self.identity == Identity::Same);
        let one = self.model.one_battery;
        self.state.send_modify(|s| {
            for slot in &mut s.battery {
                let at = match slot.part {
                    Part::Single => None,
                    Part::Left => Some(0),
                    Part::Right => Some(1),
                    Part::Case => Some(2),
                    // No Huawei report is without its sides.
                    Part::FirstEarbud | Part::SecondEarbud => continue,
                };
                let level = match at {
                    None => b.single.filter(|_| one),
                    Some(at) => b.parts.and_then(|p| p.get(at).copied()),
                };
                // A report without this part says nothing about it.
                let Some(level) = level else { continue };
                let charging = charging.and_then(|c| match c.get(at.unwrap_or(0)) {
                    Some(0) => Some(false),
                    Some(1) => Some(true),
                    Some(_) | None => None,
                });
                slot.reading = battery(level, charging, freshness);
            }
        });
    }

    fn in_ear(&self, left: Option<bool>, right: Option<bool>, freshness: Freshness) {
        if self.model.lacks(Feature::InEar).is_some() {
            return;
        }
        self.readings(|h| {
            for ear in &mut h.in_ear {
                let worn = match ear.part {
                    Part::Left => left,
                    Part::Right => right,
                    Part::Single | Part::Case | Part::FirstEarbud | Part::SecondEarbud => None,
                };
                if let Some(value) = worn {
                    ear.reading = Reading::Value { value, freshness };
                }
            }
        });
    }

    /// The device answered a change: ask what it reports now, once.
    async fn answer(&mut self, command: u16) -> Result<(), Stop> {
        let noise_question = self.noise_question();
        let Some(write) = self
            .write
            .as_mut()
            .filter(|w| !w.asked && w.before.is_none())
        else {
            return Ok(());
        };
        let (changed, request) = match write.setting {
            HuaweiSetting::NoiseControl(_) | HuaweiSetting::CancellingLevel(_) => {
                (NOISE_SET, noise_question)
            }
            HuaweiSetting::WearDetection(_) => (WEAR_SET, Request::WearDetection),
            HuaweiSetting::LowLatency(_) => (LATENCY, Request::LowLatency),
            HuaweiSetting::TouchControls(_) => (TOUCH_SET, Request::TouchControls),
            HuaweiSetting::Equalizer(_) => (EQ_SET, Request::Equalizer),
            HuaweiSetting::AiAwareness(_) => (AI_AWARENESS_SET, Request::AiAwareness),
            HuaweiSetting::AwarenessTime(_) => (AWARENESS_TIME_SET, Request::AwarenessTime),
            HuaweiSetting::DoubleTap(..) => (DOUBLE_TAP_SET, Request::DoubleTap),
            HuaweiSetting::Hold(_) => (HOLD_SET, Request::Hold),
            HuaweiSetting::HoldModes(_) => (HOLD_MODES_SET, Request::HoldModes),
            HuaweiSetting::Gesture(slot, _) => {
                (slot.ask().set_command(), Request::Gesture(slot.ask()))
            }
        };
        if command == changed {
            write.asked = true;
            if matches!(write.setting, HuaweiSetting::Gesture(..)) {
                write.due = after_reply_wait();
            }
            self.send(request).await?;
        }
        Ok(())
    }

    /// The setting in flight, if it changes `feature`.
    fn wanted(&self, feature: Feature) -> Option<HuaweiSetting> {
        self.write
            .as_ref()
            .map(|w| w.setting)
            .filter(|setting| setting.feature() == feature)
    }

    fn noise(&mut self, mode: u8, level: u8, freshness: Freshness) {
        if self.model.lacks(Feature::NoiseControl).is_some() {
            return;
        }
        let Some(value) = NoiseMode::from_byte(mode) else {
            let in_flight = self.wanted(Feature::NoiseControl).is_some()
                || self.wanted(Feature::CancellingLevel).is_some();
            // What we cannot read neither confirms a change nor ends it.
            if !in_flight {
                self.readings(|h| h.noise_control = invalid("noise control mode", mode));
            }
            return;
        };
        let cancelling = value == NoiseMode::NoiseCancelling;
        self.level = Some(level);
        if cancelling {
            if sends_strength(self.model) && self.cancelling != Some(level) {
                let device = self.state.borrow().id;
                if let Err(error) = self.kept.keep_strength(device, level) {
                    debug!(%error, "the noise cancelling strength was not kept");
                }
            }
            self.cancelling = Some(level);
        }
        let wanted = match self.wanted(Feature::NoiseControl) {
            Some(HuaweiSetting::NoiseControl(mode)) => Some(mode),
            Some(_) | None => None,
        };
        let mut heard = Heard::Nothing;
        self.readings(|h| heard = report(&mut h.noise_control, value, freshness, wanted));
        self.heard(heard);
        if self.model.lacks(Feature::CancellingLevel).is_none() {
            self.cancelling_level(level, cancelling, freshness);
        }
    }

    /// The question for the noise control mode in the form these earbuds answer.
    fn noise_question(&self) -> Request {
        if self.newer {
            Request::NoiseNewer
        } else {
            Request::Noise
        }
    }

    /// The mode was changed on the earbuds and they did not say to what: what was read is no longer the mode, and it is asked
    /// for. A change that is waiting goes on waiting for the mode it asked for.
    async fn noise_changed(&mut self) -> Result<(), Stop> {
        if self.model.lacks(Feature::NoiseControl).is_some() {
            return Ok(());
        }
        if self.wanted(Feature::NoiseControl).is_none() {
            let levels = self.model.lacks(Feature::CancellingLevel).is_none();
            self.readings(|h| {
                h.noise_control = Reading::Error(ReadError::NotReadYet);
                if levels {
                    h.cancelling_level = Reading::Error(ReadError::NotReadYet);
                }
            });
            let until = after_reply_wait();
            self.wait_until = Some(self.wait_until.map_or(until, |at| at.max(until)));
        }
        let ask = self.noise_question();
        self.send(ask).await
    }

    /// A change that waited for the mode to be asked for first is sent, unless the earbuds just said that it is so already.
    async fn send_held_mode(&mut self) -> Result<(), Stop> {
        let Some(write) = self
            .write
            .as_mut()
            .filter(|w| matches!(w.setting, HuaweiSetting::NoiseControl(_)))
        else {
            return Ok(());
        };
        let Some(bytes) = write.before.take() else {
            return Ok(());
        };
        write.due = after_reply_wait();
        self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
    }

    fn cancelling_level(&mut self, level: u8, cancelling: bool, freshness: Freshness) {
        if !cancelling {
            let reason = if keeps_level(self.model) && self.cancelling.is_none() {
                NOT_SAID
            } else {
                ONLY_CANCELLING
            };
            self.readings(|h| {
                h.cancelling_level = Reading::Unsupported {
                    reason: reason.to_owned(),
                };
            });
            return;
        }
        let value = self.model.level(level);
        let wanted = match self.wanted(Feature::CancellingLevel) {
            Some(HuaweiSetting::CancellingLevel(level)) => Some(level),
            Some(_) | None => None,
        };
        let mut heard = Heard::Nothing;
        self.readings(|h| heard = report(&mut h.cancelling_level, value, freshness, wanted));
        self.heard(heard);
    }

    /// Wearing detection or low latency.
    fn switch(&mut self, feature: Feature, what: &'static str, byte: u8, freshness: Freshness) {
        if self.model.lacks(feature).is_some() {
            return;
        }
        let wanted = match self.wanted(feature) {
            Some(
                HuaweiSetting::WearDetection(on)
                | HuaweiSetting::LowLatency(on)
                | HuaweiSetting::TouchControls(on)
                | HuaweiSetting::AiAwareness(on),
            ) => Some(on),
            Some(_) | None => None,
        };
        let value = match byte {
            0 => Ok(false),
            1 => Ok(true),
            _ if wanted.is_some() => return,
            _ => Err(byte),
        };
        let mut heard = Heard::Nothing;
        self.readings(|h| {
            let reading = if feature == Feature::LowLatency {
                &mut h.low_latency
            } else if feature == Feature::TouchControls {
                &mut h.touch_controls
            } else if feature == Feature::AiAwareness {
                &mut h.honor.ai_awareness
            } else {
                &mut h.wear_detection
            };
            match value {
                Ok(on) => heard = report(reading, on, freshness, wanted),
                Err(byte) => *reading = invalid(what, byte),
            }
        });
        self.heard(heard);
    }

    fn equalizer(&mut self, current: u8, offered: Vec<u8>, freshness: Freshness) {
        if self.model.lacks(Feature::Equalizer).is_some() {
            return;
        }
        self.offered = offered;
        let value = self.model.preset(current);
        let wanted = match self.wanted(Feature::Equalizer) {
            Some(HuaweiSetting::Equalizer(preset)) => Some(preset),
            Some(_) | None => None,
        };
        let mut heard = Heard::Nothing;
        let offered = self.offered.clone();
        self.readings(|h| {
            h.eq_offered = offered;
            heard = report(&mut h.eq_preset, value, freshness, wanted);
        });
        self.heard(heard);
    }

    fn heard(&mut self, heard: Heard) {
        match heard {
            // Another value may precede the change; it waits until its time is over.
            Heard::Nothing | Heard::Another => {}
            Heard::Wanted => self.conclude(WriteOutcome::Confirmed),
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
        match self.begin(setting) {
            Ok(Some((setting, bytes))) => {
                let mut write = Write {
                    setting,
                    due: after_reply_wait(),
                    asked: false,
                    before: None,
                    hold: None,
                    reply,
                };
                if self.asks_first(setting) {
                    write.before = Some(bytes);
                    self.write = Some(write);
                    let ask = self.noise_question();
                    return self.send(ask).await;
                }
                if let HuaweiSetting::Gesture(slot, _) = setting {
                    write.before = Some(bytes);
                    self.write = Some(write);
                    return self.ask_before(slot).await;
                }
                self.write = Some(write);
                self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
            }
            Ok(None) => {
                let _ = reply.send(Ok(WriteOutcome::Confirmed));
                Ok(())
            }
            Err(error) => {
                let _ = reply.send(Err(error));
                Ok(())
            }
        }
    }

    /// Nothing is changed on earbuds that did not say they are the model of their name.
    fn same_model(&self, feature: Feature) -> Result<(), ApiError> {
        match self.identity {
            Identity::Same => Ok(()),
            Identity::Other => Err(ApiError::Refused {
                reason: OTHER_MODEL,
            }),
            Identity::Unknown => Err(ApiError::StateUnknown {
                feature: words(feature),
            }),
        }
    }

    /// Whether the earbuds are asked for the mode before a change that looks done: the oldest models do not always say that
    /// their mode was changed on them.
    fn asks_first(&self, setting: HuaweiSetting) -> bool {
        let HuaweiSetting::NoiseControl(mode) = setting else {
            return false;
        };
        oldest_form(self.model) && self.state.borrow().huawei.as_ref().is_some_and(|h| {
            matches!(
                &h.noise_control,
                Reading::Value { value: WriteState::Pending { requested, last_confirmed, .. }, .. }
                    if *requested == mode && *last_confirmed == mode
            )
        })
    }

    /// Why the earbuds do not list what is asked for, where they say what they take.
    fn offers_value(&self, setting: HuaweiSetting) -> Result<(), ApiError> {
        if let HuaweiSetting::Equalizer(preset) = setting
            && !self.offers(preset)
        {
            return Err(ApiError::Refused {
                reason: NOT_OFFERED,
            });
        }
        if let HuaweiSetting::DoubleTap(_, tap) = setting
            && !self.offers_tap(tap)
        {
            return Err(ApiError::Refused {
                reason: honor::TAP_NOT_OFFERED,
            });
        }
        if let HuaweiSetting::Gesture(slot, action) = setting {
            self.offers_gesture(slot, action)?;
        }
        Ok(())
    }

    /// The bytes of the change, or `None` when the device reported the value on this link already.
    fn begin(&mut self, setting: Setting) -> Result<Option<(HuaweiSetting, Vec<u8>)>, ApiError> {
        let setting = own(setting, self.model)?;
        let feature = setting.feature();
        if let Some(reason) = crate::huawei::refuses(self.model, feature) {
            return Err(ApiError::Refused { reason });
        }
        self.same_model(feature)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        self.offers_value(setting)?;
        let held = self
            .state
            .borrow()
            .huawei
            .as_ref()
            .and_then(|h| match setting {
                HuaweiSetting::DoubleTap(side, _) => crate::huawei::tap_no_way_back(h, side),
                HuaweiSetting::Gesture(slot, _) => gesture_no_way_back(self.model, h, slot),
                HuaweiSetting::NoiseControl(_)
                | HuaweiSetting::CancellingLevel(_)
                | HuaweiSetting::WearDetection(_)
                | HuaweiSetting::LowLatency(_)
                | HuaweiSetting::TouchControls(_)
                | HuaweiSetting::Equalizer(_)
                | HuaweiSetting::AiAwareness(_)
                | HuaweiSetting::AwarenessTime(_)
                | HuaweiSetting::Hold(_)
                | HuaweiSetting::HoldModes(_) => crate::huawei::no_way_back(self.model, feature, h),
            });
        if let Some(reason) = held {
            return Err(ApiError::Refused { reason });
        }
        let bytes = self.bytes_of(setting)?;
        let old = oldest_form(self.model);
        let now = self.clock.now();
        let mut begun = Err(ApiError::StateUnknown {
            feature: words(feature),
        });
        self.readings(|h| {
            begun = match setting {
                // On the oldest models a mode that is shown already is asked for before it is called done.
                HuaweiSetting::NoiseControl(v) if old => {
                    start_and_ask(&mut h.noise_control, v, now, feature)
                }
                HuaweiSetting::NoiseControl(v) => start(&mut h.noise_control, v, now, feature),
                HuaweiSetting::CancellingLevel(v) => {
                    start(&mut h.cancelling_level, v, now, feature)
                }
                HuaweiSetting::WearDetection(v) => start(&mut h.wear_detection, v, now, feature),
                HuaweiSetting::LowLatency(v) => start(&mut h.low_latency, v, now, feature),
                HuaweiSetting::TouchControls(v) => start(&mut h.touch_controls, v, now, feature),
                HuaweiSetting::Equalizer(v) => start(&mut h.eq_preset, v, now, feature),
                HuaweiSetting::AiAwareness(_)
                | HuaweiSetting::AwarenessTime(_)
                | HuaweiSetting::DoubleTap(..)
                | HuaweiSetting::Hold(_)
                | HuaweiSetting::HoldModes(_) => honor::begin(&mut h.honor, setting, now, feature),
                HuaweiSetting::Gesture(slot, v) => match slot_of(h, slot) {
                    Some(one) => start(&mut one.reading, v, now, feature),
                    None => Err(ApiError::StateUnknown {
                        feature: words(feature),
                    }),
                },
            }
        });
        Ok(begun?.then_some((setting, bytes)))
    }

    /// The bytes that ask for `setting`, or why they cannot be made.
    fn bytes_of(&self, setting: HuaweiSetting) -> Result<Vec<u8>, ApiError> {
        encode(self.model, self.request(setting)).map_err(|r| {
            if r == Refusal::LevelUnknown && sends_strength(self.model) {
                ApiError::Refused {
                    reason: STRENGTH_UNKNOWN,
                }
            } else {
                refused(r, setting.feature())
            }
        })
    }

    fn request(&self, setting: HuaweiSetting) -> Request {
        match setting {
            HuaweiSetting::NoiseControl(mode) if self.newer => Request::SetNoiseResume(mode),
            HuaweiSetting::NoiseControl(mode) => Request::SetNoise {
                mode,
                level: if repeats_level(self.model) {
                    self.level
                } else {
                    self.cancelling
                },
            },
            HuaweiSetting::CancellingLevel(level) => Request::SetLevel(level),
            HuaweiSetting::WearDetection(on) => Request::SetWearDetection(on),
            HuaweiSetting::LowLatency(on) => Request::SetLowLatency(on),
            HuaweiSetting::TouchControls(on) => Request::SetTouchControls(on),
            HuaweiSetting::Equalizer(preset) => Request::SetEqualizer(preset),
            HuaweiSetting::AiAwareness(on) => Request::SetAiAwareness(on),
            HuaweiSetting::AwarenessTime(time) => Request::SetAwarenessTime(time),
            HuaweiSetting::DoubleTap(side, tap) => Request::SetDoubleTap(side, tap),
            HuaweiSetting::Hold(action) => Request::SetHold(action),
            HuaweiSetting::HoldModes(modes) => Request::SetHoldModes(modes),
            HuaweiSetting::Gesture(slot, action) => Request::SetGesture(slot, action),
        }
    }

    /// Whether the earbuds list this preset. Some do not list any; the model's row decides then,
    /// and it decides about a preset it does not have.
    fn offers(&self, preset: EqPreset) -> bool {
        self.offered.is_empty()
            || self
                .model
                .preset_number(preset)
                .is_none_or(|number| self.offered.contains(&number))
    }

    /// No report of the value asked for came in time.
    fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        let feature = write.setting.feature();
        self.readings(|h| match feature {
            Feature::NoiseControl => expire(&mut h.noise_control),
            Feature::CancellingLevel => expire(&mut h.cancelling_level),
            Feature::WearDetection => expire(&mut h.wear_detection),
            Feature::LowLatency => expire(&mut h.low_latency),
            Feature::TouchControls => expire(&mut h.touch_controls),
            Feature::Equalizer => expire(&mut h.eq_preset),
            Feature::InEar => {}
            Feature::AiAwareness
            | Feature::AwarenessTime
            | Feature::DoubleTap
            | Feature::Hold
            | Feature::HoldModes => honor::not_confirmed(&mut h.honor, feature),
            Feature::Gestures => {
                for one in &mut h.gestures {
                    expire(&mut one.reading);
                }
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
    fn readings(&self, change: impl FnOnce(&mut HuaweiReadings)) {
        self.state.send_modify(|s| {
            if let Some(h) = s.huawei.as_mut() {
                change(h);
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

/// Whether the earbuds say they are this model: by the number, or by the model code where the row has
/// one. `None` when they say nothing that can be checked.
fn says_same(model: &HuaweiModel, number: Option<&str>, code: Option<&str>) -> Option<bool> {
    let by_code = model.code.is_some();
    let said = [number, code.filter(|_| by_code)];
    let mut said = said.into_iter().flatten().peekable();
    if !model.can_be_checked() || said.peek().is_none() {
        return None;
    }
    Some(said.any(|text| model.reports(text) || model.has_code(text)))
}

fn after_reply_wait() -> Instant {
    let now = Instant::now();
    now.checked_add(REPLY_WAIT).unwrap_or(now)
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
