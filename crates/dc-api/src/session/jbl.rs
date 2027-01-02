// The order of the requests at connect, the wait of 2.5 s for the information the device sends by
// itself and the pause between two writes are facts from Limplom/jblcli
// `src/jblcli/drivers/hp_bes.py` (0376a54, Unlicense), mauricioprado00/jbl-ctl `jbl.py` (0927c9f,
// MIT) and AhmadRun/jbl-control `bin/jbl/device.py` (a276b85, MIT), read 2026-12-20; see
// `docs/jbl-id-audit.md`. The code is ours.

//! The JBL session, over the control link. `docs/jbl-id-audit.md` names the evidence.
//!
//! - **Whose link it is comes first.** The link's LE address was found by its name, which proves
//!   nothing. The device information (`12`) comes by itself when notifications are switched on;
//!   if it has not within 2.5 s it is asked for, once. Only when it holds the paired device's
//!   address and the model's product id is anything read, shown or changed. Otherwise the session
//!   ends with [`JblReadings::link_refused`] set and `initialised` false, and the supervisor goes
//!   on over Fast Pair.
//! - One request at a time: the next goes out once the last was answered, refused, or 4 s passed
//!   (jbl-ctl waits as long), and never within 450 ms of it: frames written back to back are
//!   dropped by the firmware (jbl-control). A reading without an answer is `NoReply`.
//! - Every value is a `Snapshot`: that the device reports a change on its own is not shown for
//!   every model.
//! - A change is sent once, after the device reported the setting on this link. A report of the
//!   value asked for confirms it. When the device acknowledges the change, reports another value,
//!   or says nothing for 1.5 s, the setting is asked for once more. Without a matching report
//!   within 5 s, or when the device refuses it, the change is not confirmed, and the last value reported
//!   is the one the device still has. An acknowledgement confirms nothing (rule H5).
//! - There is no silence check (rule H6).

use std::collections::VecDeque;
use std::convert::Infallible;
use std::future::pending;
use std::time::Duration;

use dc_core::{Clock, DeviceClass, Freshness, LinkState, Part, ReadError, Reading};
use dc_protocol::jbl::four;
use dc_protocol::jbl::frame::frames;
use dc_protocol::jbl::guard::{Refusal, encode};
use dc_protocol::jbl::messages::{
    Batteries, Info, Level, Message, Request, STATUS, TouchKeys, Unit, Unreadable, VoiceAware,
    VoiceLevel, decode_all,
};
use dc_protocol::jbl::models::{Dialect, JblModel};
use dc_transport::Link;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until};
use tracing::{Instrument as _, debug, info, info_span};

mod values;

use self::values::{
    Kept, command_of, error_of, feature, invalid, level, no_value, not_on_model, not_read_yet, own,
    raw_level, read_request, set_request, start, unanswered,
};
use super::SessionCommand;
use super::reading::{fail, first_read_over, observe, reopen, waiting_since};
use super::sony_v1::SessionEnd;
use crate::jbl::{
    JblReadings, JblSetting, NO_IDENTITY, NOT_OPENED, OTHER_DEVICE, OTHER_PRODUCT, TOUCH_KEPT,
    TOUCH_NO_MODES, TOUCH_NOT_SAID, TouchSet, for_setting, jbl_unreadable,
};
use crate::{ApiError, DeviceSnapshot, REPLY_WAIT, Setting, WriteOutcome};

/// How long the device information may take to come by itself.
const PUSH_WAIT: Duration = Duration::from_millis(2500);
/// How long an answer is waited for before the next request.
const ANSWER_WAIT: Duration = Duration::from_secs(4);
/// After so long without an answer none is expected any more.
const FORGET: Duration = Duration::from_secs(30);
/// The shortest time between two writes to the device.
const PACE: Duration = Duration::from_millis(450);
/// How long after a change the setting is asked for, when the device said nothing.
const READ_BACK_AFTER: Duration = Duration::from_millis(1500);
/// Why a reading the device refuses has no value.
const REFUSED: &str = "the device refuses this request";
/// What the user is told when the device refuses a change.
const CHANGE_REFUSED: ApiError = ApiError::Refused {
    reason: "the device refused the change",
};

/// Drives one JBL device over `link`, the link of the paired device at `address`, until the link
/// closes, the link proves not to be this device's, or [`SessionCommand::Close`] arrives (or
/// every command sender is dropped). On return every value is stale. `initialised` says whether
/// the link was shown to be this device's.
pub(crate) async fn run_jbl(
    link: Link,
    model: &'static JblModel,
    address: [u8; 6],
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
) -> SessionEnd {
    let span = info_span!("session", device = %state.borrow().id.short());
    let session = Session {
        rx: link.rx,
        tx: link.tx,
        model,
        address,
        clock,
        state,
        commands,
        initialised: false,
        sent_at: None,
        asked: None,
        owed: Vec::new(),
        reads: VecDeque::new(),
        write: None,
        battery_in_info: false,
        kept: Kept {
            voice: VoiceLevel::Low,
            touch: [None; 2],
        },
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
    /// The link is not shown to be this device's, for this reason.
    NotThisDevice(&'static str),
}

/// The change in flight.
#[derive(Debug)]
struct Write {
    setting: JblSetting,
    /// When it was sent; `None` while it waits for its turn.
    sent: Option<Instant>,
    /// When the setting is asked for again; `None` once it was.
    read_back: Option<Instant>,
    /// Whether the device has to say what it does now before this may go out.
    before: Before,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

/// What a change needs before it is sent. Touch controls are built from what both earbuds do now, and that may have been changed in JBL's
/// app since it was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Before {
    /// The question is still to be sent.
    Ask,
    /// Its answer is waited for.
    Asked,
    /// Nothing more.
    Ready,
}

impl Before {
    fn of(setting: JblSetting) -> Self {
        if read_request(setting) == Request::Touch {
            Self::Ask
        } else {
            Self::Ready
        }
    }
}

impl Write {
    /// When it is given up.
    fn due(&self) -> Option<Instant> {
        Some(after(self.sent?, REPLY_WAIT))
    }
}

struct Session {
    rx: mpsc::Receiver<Vec<u8>>,
    tx: mpsc::Sender<Vec<u8>>,
    model: &'static JblModel,
    /// The paired device's address, in the order it is written.
    address: [u8; 6],
    clock: Clock,
    state: watch::Sender<DeviceSnapshot>,
    commands: mpsc::Receiver<SessionCommand>,
    /// The link is this device's.
    initialised: bool,
    /// When the last frame was written.
    sent_at: Option<Instant>,
    /// The request waiting for its answer, and when the wait ends.
    asked: Option<(Request, Instant)>,
    /// The questions that got no answer in time, and when they were given up. An answer does not say which question it is to, so the next
    /// one to the same question may be the late one: it confirms no change.
    owed: Vec<(Request, Instant)>,
    /// What is still to be asked.
    reads: VecDeque<Request>,
    write: Option<Write>,
    /// The device information has the battery.
    battery_in_info: bool,
    /// What the device reported last that goes along with a change.
    kept: Kept,
}

impl Session {
    async fn run(mut self) -> SessionEnd {
        info!("session started");
        self.start();
        let stop = match self.identify().await {
            Ok(()) => {
                let Err(stop) = self.serve().await;
                stop
            }
            Err(stop) => stop,
        };
        self.finish(stop);
        info!(?stop, "session ended");
        SessionEnd {
            initialised: self.initialised,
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
            if s.gfps.is_some() || s.jbl.as_ref().is_none_or(|j| j.link_refused.is_some()) {
                jbl_unreadable(s, model, &ReadError::NotReadYet);
            }
            for part in &mut s.battery {
                not_read_yet(&mut part.reading);
            }
            not_read_yet(&mut s.firmware);
            if let Some(j) = s.jbl.as_mut() {
                not_read_yet(&mut j.noise_control);
                not_read_yet(&mut j.noise_cancelling_level);
                not_read_yet(&mut j.equalizer);
                not_read_yet(&mut j.spatial_sound);
                not_read_yet(&mut j.low_volume_equalizer);
                not_read_yet(&mut j.voice_prompts);
                not_read_yet(&mut j.voice_aware);
                not_read_yet(&mut j.balance);
                not_read_yet(&mut j.power_off);
                not_read_yet(&mut j.adaptive_noise_cancelling);
                not_read_yet(&mut j.auto_compensation);
                not_read_yet(&mut j.auto_play);
                not_read_yet(&mut j.left_touch);
                not_read_yet(&mut j.right_touch);
            }
        });
    }

    /// Waits until the device information shows whose link this is. Nothing else is sent, and no
    /// other frame is read.
    async fn identify(&mut self) -> Result<(), Stop> {
        // What is sent while it does not say so, each after this long.
        let mut steps = match self.model.dialect {
            // The newest devices say nothing of it by themselves. The question comes first: only a device that leaves it unanswered
            // is told what kind of host this is, before it is shown to be ours.
            Dialect::Four => vec![
                (PACE, Request::Info),
                (PUSH_WAIT, Request::Hello),
                (PACE, Request::Info),
            ],
            Dialect::Direct | Dialect::Feature => vec![(PUSH_WAIT, Request::Info)],
        }
        .into_iter();
        let mut next = steps.next();
        let wait = |next: Option<(Duration, Request)>| {
            after(Instant::now(), next.map_or(ANSWER_WAIT, |(wait, _)| wait))
        };
        let mut due = wait(next);
        loop {
            tokio::select! {
                bytes = self.rx.recv() => {
                    let bytes = bytes.ok_or(Stop::LinkLost)?;
                    for message in self.said(&bytes) {
                        if let Message::Info(Ok(info)) = message {
                            return self.identified(info);
                        }
                    }
                }
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => {
                        let refused = own(setting, self.model).map(feature);
                        let _ = reply.send(Err(match refused {
                            Ok(feature) => ApiError::StateUnknown { feature },
                            Err(error) => error,
                        }));
                    }
                    Some(SessionCommand::Refresh | SessionCommand::Allow(_)) => {}
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = sleep_until(due) => {
                    let Some((_, request)) = next else {
                        return Err(Stop::NotThisDevice(NO_IDENTITY));
                    };
                    self.send(request).await?;
                    next = steps.next();
                    due = wait(next);
                }
            }
        }
    }

    fn identified(&mut self, info: Info) -> Result<(), Stop> {
        // No source says which way round the newest frames have the address.
        let turned =
            self.model.dialect == Dialect::Four && info.address.iter().rev().eq(&self.address);
        if info.address != self.address && !turned {
            return Err(Stop::NotThisDevice(OTHER_DEVICE));
        }
        if !self.model.has_id(info.product_id) {
            debug!(product_id = info.product_id, "another product id");
            return Err(Stop::NotThisDevice(OTHER_PRODUCT));
        }
        self.initialised = true;
        self.info(info);
        self.ask_all(false);
        Ok(())
    }

    /// Everything a notification says that this app reads.
    fn said(&self, bytes: &[u8]) -> Vec<Message> {
        match self.model.dialect {
            Dialect::Four => four::messages(self.model, bytes),
            Dialect::Direct | Dialect::Feature => frames(bytes)
                .iter()
                .flat_map(|frame| {
                    // Only the command is logged: other frames carry the name or the address.
                    debug!(command = frame.command, "frame");
                    decode_all(frame)
                })
                .collect(),
        }
    }

    /// The firmware, and the battery of the headphones that have it there.
    fn info(&mut self, info: Info) {
        self.firmware(info);
        if self.model.class == DeviceClass::Headphones
            && let Some(unit) = info.battery
            && matches!(unit.level, Level::Percent(_))
        {
            self.battery_in_info = true;
            self.batteries(Ok(Batteries {
                left: unit,
                right: unit,
                case: unit,
            }));
        }
    }

    fn firmware(&self, info: Info) {
        let [a, b, c] = info.firmware;
        let freshness = self.now_read();
        self.state.send_modify(|s| {
            s.firmware = Reading::Value {
                value: format!("{a}.{b}.{c}"),
                freshness,
            };
        });
    }

    /// Queues every request the model answers, but none that is queued already. `again`: the device information was read before, and its
    /// battery may have changed.
    fn ask_all(&mut self, again: bool) {
        let model = self.model;
        for (has, request) in [
            (self.battery_in_info && again, Request::Info),
            (true, Request::Battery),
            (model.noise_control, Request::NoiseMode),
            (model.anc_level, Request::AncLevel),
            (model.equalizer, Request::Equalizer),
            (model.spatial, Request::Spatial),
            (model.low_volume_eq, Request::LowVolumeEq),
            (model.voice_prompts, Request::VoicePrompts),
            (model.voice_aware, Request::VoiceAware),
            (model.balance, Request::Balance),
            (model.power_off, Request::Status),
            (model.adaptive, Request::Adaptive),
            (model.compensation, Request::Compensation),
            (model.auto_play, Request::AutoPlay),
            (model.touch.is_some(), Request::Touch),
        ] {
            if has && !self.reads.contains(&request) {
                self.reads.push_back(request);
            }
        }
    }

    async fn serve(&mut self) -> Result<Infallible, Stop> {
        loop {
            self.advance().await?;
            let due = self.next_due();
            tokio::select! {
                bytes = self.rx.recv() => self.receive(&bytes.ok_or(Stop::LinkLost)?),
                command = self.commands.recv() => match command {
                    Some(SessionCommand::Set(setting, reply)) => self.set(setting, reply),
                    Some(SessionCommand::Refresh) => self.ask_all(true),
                    Some(SessionCommand::Allow(_)) => {}
                    Some(SessionCommand::Close) | None => return Err(Stop::Closed),
                },
                () = wait_for(due) => self.timer(),
            }
        }
    }

    /// When a frame may be written again.
    fn free_at(&self) -> Option<Instant> {
        self.sent_at.map(|at| after(at, PACE))
    }

    /// Whether something waits only for its turn.
    fn has_next(&self) -> bool {
        match &self.write {
            Some(write) => write.sent.is_none(),
            None => !self.reads.is_empty(),
        }
    }

    fn next_due(&self) -> Option<Instant> {
        let write = self.write.as_ref();
        let read_back = write
            .and_then(|w| w.read_back)
            .map(|at| self.free_at().map_or(at, |free| at.max(free)));
        let next = (self.asked.is_none() && self.has_next())
            .then(|| self.free_at())
            .flatten();
        [
            self.asked.map(|(_, due)| due),
            write.and_then(Write::due),
            read_back,
            next,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    /// Sends what may be sent now: one frame at most.
    async fn advance(&mut self) -> Result<(), Stop> {
        let now = Instant::now();
        if self.asked.is_none() && self.reads.is_empty() {
            // The last read was answered or given up. Nothing else may come that would say so later.
            first_read_over(&self.state);
        }
        if self.asked.is_some() || self.free_at().is_some_and(|at| at > now) {
            return Ok(());
        }
        if self.write.as_ref().is_some_and(|w| w.sent.is_none()) {
            // What already arrived is no answer to this change.
            while let Ok(bytes) = self.rx.try_recv() {
                self.receive(&bytes);
            }
        }
        let request = match self.write.as_mut() {
            Some(write) if write.sent.is_none() && write.before != Before::Ready => {
                write.before = Before::Asked;
                self.asked = Some((Request::Touch, after(now, ANSWER_WAIT)));
                Request::Touch
            }
            Some(write) if write.sent.is_none() => {
                write.sent = Some(now);
                write.read_back = Some(after(now, READ_BACK_AFTER));
                let Some(request) = set_request(self.model, write.setting, self.kept) else {
                    // It could be built when the change was accepted.
                    self.not_confirmed();
                    return Ok(());
                };
                request
            }
            Some(write) if write.read_back.is_some_and(|at| at <= now) => {
                write.read_back = None;
                read_request(write.setting)
            }
            Some(_) => return Ok(()),
            None => {
                let Some(request) = self.reads.pop_front() else {
                    return Ok(());
                };
                self.asked = Some((request, after(now, ANSWER_WAIT)));
                request
            }
        };
        self.send(request).await
    }

    async fn send(&mut self, request: Request) -> Result<(), Stop> {
        match encode(self.model, request) {
            Ok(bytes) => {
                self.sent_at = Some(Instant::now());
                self.tx.send(bytes).await.map_err(|_| Stop::LinkLost)
            }
            Err(error) => {
                debug!(%error, "request not sent");
                Ok(())
            }
        }
    }

    fn timer(&mut self) {
        let now = Instant::now();
        if let Some((request, due)) = self.asked
            && due <= now
        {
            self.asked = None;
            self.owed.push((request, now));
            self.no_answer(request, &Reading::Error(ReadError::NoReply));
            if request == Request::Touch {
                self.touch_not_said();
            }
        }
        if self
            .write
            .as_ref()
            .and_then(Write::due)
            .is_some_and(|due| due <= now)
        {
            self.not_confirmed();
        }
    }

    /// What `request` asked for becomes `shown`, unless a value was reported on this link.
    fn no_answer(&self, request: Request, shown: &Reading<Infallible>) {
        self.state.send_modify(|s| {
            if request == Request::Battery || request == Request::Info {
                for part in &mut s.battery {
                    unanswered(&mut part.reading, shown);
                }
            }
            if let Some(j) = s.jbl.as_mut() {
                match request {
                    Request::NoiseMode => unanswered(&mut j.noise_control, shown),
                    Request::AncLevel => unanswered(&mut j.noise_cancelling_level, shown),
                    Request::Equalizer => unanswered(&mut j.equalizer, shown),
                    Request::Spatial => unanswered(&mut j.spatial_sound, shown),
                    Request::LowVolumeEq => unanswered(&mut j.low_volume_equalizer, shown),
                    Request::VoicePrompts => unanswered(&mut j.voice_prompts, shown),
                    Request::VoiceAware => unanswered(&mut j.voice_aware, shown),
                    Request::Balance => unanswered(&mut j.balance, shown),
                    Request::Status => unanswered(&mut j.power_off, shown),
                    Request::Adaptive => unanswered(&mut j.adaptive_noise_cancelling, shown),
                    Request::Compensation => unanswered(&mut j.auto_compensation, shown),
                    Request::AutoPlay => unanswered(&mut j.auto_play, shown),
                    Request::Touch => {
                        unanswered(&mut j.left_touch, shown);
                        unanswered(&mut j.right_touch, shown);
                    }
                    Request::Info
                    | Request::Battery
                    | Request::Hello
                    | Request::SetAdaptive(_)
                    | Request::SetCompensation(_)
                    | Request::SetAutoPlay(_)
                    | Request::SetTouch(..)
                    | Request::SetNoiseMode(_)
                    | Request::SetAncLevel(_)
                    | Request::SetEqualizer(_)
                    | Request::SetSpatial(_)
                    | Request::SetLowVolumeEq(_)
                    | Request::SetVoicePrompts(_)
                    | Request::SetVoiceAware(..)
                    | Request::SetBalance(_)
                    | Request::SetPowerOff(_) => {}
                }
            }
        });
    }

    fn receive(&mut self, bytes: &[u8]) {
        for message in self.said(bytes) {
            self.message(&message);
        }
    }

    fn message(&mut self, message: &Message) {
        match *message {
            Message::Info(Ok(info)) => {
                self.answered(Request::Info);
                self.info(info);
            }
            Message::Battery(batteries) => {
                self.answered(Request::Battery);
                self.batteries(batteries);
            }
            Message::NoiseMode(v) => {
                self.report(Request::NoiseMode, v.map(JblSetting::NoiseControl));
            }
            Message::AncLevel(v) => {
                self.report(Request::AncLevel, v.map(JblSetting::NoiseCancellingLevel));
            }
            Message::Equalizer(v) => {
                self.report(Request::Equalizer, v.map(JblSetting::Equalizer));
            }
            Message::Spatial(v) => self.report(Request::Spatial, v.map(JblSetting::SpatialSound)),
            Message::LowVolumeEq(v) => {
                self.report(Request::LowVolumeEq, v.map(JblSetting::LowVolumeEqualizer));
            }
            Message::VoicePrompts(v) => {
                self.report(Request::VoicePrompts, v.map(JblSetting::VoicePrompts));
            }
            Message::VoiceAware(v) => {
                let value = v.map(|(on, level)| {
                    self.kept.voice = level;
                    JblSetting::VoiceAware(if on { level.on() } else { VoiceAware::Off })
                });
                self.report(Request::VoiceAware, value);
            }
            Message::Balance(v) => self.report(Request::Balance, v.map(JblSetting::Balance)),
            Message::PowerOff(v) => self.report(Request::Status, v.map(JblSetting::PowerOff)),
            Message::Adaptive(v) => {
                self.report(
                    Request::Adaptive,
                    v.map(JblSetting::AdaptiveNoiseCancelling),
                );
            }
            Message::Compensation(v) => {
                self.report(Request::Compensation, v.map(JblSetting::AutoCompensation));
            }
            Message::AutoPlay(v) => self.report(Request::AutoPlay, v.map(JblSetting::AutoPlay)),
            Message::Touch(ears) => self.touch(ears),
            Message::NoiseAnswer => self.noise_answered(),
            Message::Refused(command) => self.refused(command),
            Message::Acknowledged(command) => self.acknowledged(command),
            // A status without the automatic power off: it is there, and does not say it.
            Message::Other(STATUS) => {
                self.answered(Request::Status);
                self.no_answer(Request::Status, &Reading::Error(ReadError::NotReported));
            }
            Message::Info(Err(_)) | Message::Other(_) => {}
        }
    }

    /// The answer to `request` came, if that is what is waited for.
    fn answered(&mut self, request: Request) {
        if self.asked.is_some_and(|(asked, _)| asked == request) {
            self.asked = None;
        }
    }

    /// One answer has both earbuds; one that is not in it is not reported.
    fn touch(&mut self, ears: [Option<TouchKeys>; 2]) {
        self.kept.touch = ears;
        let late = self.was_owed(Request::Touch);
        let [left, right] = ears.map(|keys| keys.map(TouchKeys::set));
        for setting in [
            left.map(JblSetting::LeftTouch),
            right.map(JblSetting::RightTouch),
        ]
        .into_iter()
        .flatten()
        {
            self.report_as(Request::Touch, Ok(setting), late);
        }
        self.answered(Request::Touch);
        self.no_answer(Request::Touch, &Reading::Error(ReadError::NotReported));
        self.touch_said(late);
    }

    /// The earbuds said what they do now: the change that waited for it may go out, unless it may not replace that. A late answer is of
    /// another time, so they are asked once more.
    fn touch_said(&mut self, late: bool) {
        let Some(write) = self.write.as_mut().filter(|w| w.before == Before::Asked) else {
            return;
        };
        if late {
            write.before = Before::Ask;
            return;
        }
        write.before = Before::Ready;
        let setting = write.setting;
        if let Err(error) = self.refused_touch(setting) {
            self.give_up(error);
        }
    }

    /// The question before a change of the touch controls got no answer: the change is not sent.
    fn touch_not_said(&mut self) {
        if self
            .write
            .as_ref()
            .is_some_and(|w| w.before == Before::Asked)
        {
            self.give_up(ApiError::Refused {
                reason: TOUCH_NOT_SAID,
            });
        }
    }

    /// Ends the change in flight with an error.
    fn give_up(&mut self, error: ApiError) {
        if let Some(write) = self.write.take() {
            self.readings(|j| for_setting!(j, write.setting, |r, v| fail(r, v)));
            let _ = write.reply.send(Err(error));
        }
    }

    /// One answer has both of these: neither is asked for after it, and one that was not in it is not reported.
    fn noise_answered(&mut self) {
        for request in [Request::Adaptive, Request::Compensation] {
            if self.model_has(request) {
                self.answered(request);
                self.reads.retain(|r| *r != request);
                self.no_answer(request, &Reading::Error(ReadError::NotReported));
            }
        }
    }

    /// The status that comes with it has values nobody knows.
    fn acknowledged(&mut self, command: u8) {
        if let Some(write) = self.write.as_mut()
            && write.sent.is_some()
            && write.read_back.is_some()
            && command
                == set_request(self.model, write.setting, self.kept)
                    .map_or(0, |r| command_of(self.model, r))
        {
            write.read_back = Some(Instant::now());
        }
    }

    /// The device refuses `command`: the change just sent, or the request waited for.
    fn refused(&mut self, command: u8) {
        if let Some((request, _)) = self.asked
            && command == command_of(self.model, request)
        {
            self.asked = None;
            self.no_answer(
                request,
                &Reading::Unsupported {
                    reason: REFUSED.to_owned(),
                },
            );
            if request == Request::Touch {
                self.touch_not_said();
            }
            return;
        }
        // Once the setting was asked for again, a refusal may be of that request.
        if self.write.as_ref().is_some_and(|w| {
            w.sent.is_some()
                && w.read_back.is_some()
                && command
                    == set_request(self.model, w.setting, self.kept)
                        .map_or(0, |r| command_of(self.model, r))
        }) {
            self.give_up(CHANGE_REFUSED);
        }
    }

    fn batteries(&self, batteries: Result<Batteries, Unreadable>) {
        let freshness = self.now_read();
        self.state.send_modify(|s| {
            for slot in &mut s.battery {
                slot.reading = match batteries {
                    Err(error) => invalid(error),
                    Ok(b) => match slot.part {
                        Part::Left => level(b.left, freshness),
                        Part::Right => level(b.right, freshness),
                        Part::Case => level(b.case, freshness),
                        Part::FirstEarbud | Part::SecondEarbud => {
                            Reading::Error(ReadError::NotReported)
                        }
                        // Headphones report their one battery on both sides.
                        Part::Single if b.left.level == b.right.level => {
                            let agreed = b.left.charging.filter(|_| b.left == b.right);
                            let unit = Unit {
                                charging: agreed,
                                ..b.left
                            };
                            level(unit, freshness)
                        }
                        Part::Single => Reading::Error(ReadError::InvalidValue {
                            what: "battery level (the two sides differ)",
                            raw: raw_level(b.right),
                        }),
                    },
                };
            }
        });
    }

    /// The device reported a setting: it confirms the change in flight, or keeps it waiting.
    fn report(&mut self, request: Request, reported: Result<JblSetting, Unreadable>) {
        let late = self.was_owed(request);
        self.report_as(request, reported, late);
    }

    /// Whether an answer to `request` is still to come from before the change in flight. The oldest one is taken to come first.
    fn was_owed(&mut self, request: Request) -> bool {
        self.owed.retain(|(_, at)| at.elapsed() < FORGET);
        let at = self.owed.iter().position(|(owed, _)| *owed == request);
        let given_up = at.map(|at| self.owed.remove(at).1);
        let sent = self.write.as_ref().and_then(|w| w.sent);
        given_up.is_some_and(|at| sent.is_none_or(|sent| sent >= at))
    }

    /// [`Self::report`]; with `late` it is no answer to the change in flight, and the value is asked for again.
    fn report_as(
        &mut self,
        request: Request,
        reported: Result<JblSetting, Unreadable>,
        late: bool,
    ) {
        self.answered(request);
        if !self.model_has(request) {
            return;
        }
        let mut write = self
            .write
            .as_mut()
            .filter(|w| read_request(w.setting) == request);
        let value = match reported {
            Ok(value) => value,
            // What we cannot read neither confirms a change nor ends it.
            Err(_) if write.is_some() => return,
            Err(error) => {
                let shown = Reading::<Infallible>::Error(error_of(error));
                self.unreadable(request, &shown);
                return;
            }
        };
        // A change still waiting for its turn is met by this report as well, and is not sent then.
        let confirmed = !late && write.as_ref().is_some_and(|w| w.setting == value);
        // Another value after the change went out: ask once more, now.
        if let Some(write) = write.as_mut()
            && write.sent.is_some()
            && (write.read_back.is_some() || late)
            && !confirmed
        {
            write.read_back = Some(Instant::now());
        }
        let waiting = write.is_some() && !confirmed;
        let freshness = self.now_read();
        self.readings(|j| {
            for_setting!(j, value, |r, v| {
                let since = waiting_since(r);
                observe(r, v, freshness);
                // Another value may be older than the change: only the read-back or the time ends it.
                if waiting && let Some(since) = since {
                    reopen(r, since);
                }
            });
        });
        if confirmed {
            self.conclude(WriteOutcome::Confirmed);
        }
    }

    /// Whether the model's table has the setting `request` reads (rule A10): a report of another
    /// one is not shown.
    fn model_has(&self, request: Request) -> bool {
        dc_protocol::jbl::guard::allowed(self.model, request)
    }

    /// A report we cannot read replaces the value.
    fn unreadable(&self, request: Request, shown: &Reading<Infallible>) {
        self.readings(|j| match request {
            Request::NoiseMode => j.noise_control = no_value(shown),
            Request::AncLevel => j.noise_cancelling_level = no_value(shown),
            Request::Equalizer => j.equalizer = no_value(shown),
            Request::Spatial => j.spatial_sound = no_value(shown),
            Request::LowVolumeEq => j.low_volume_equalizer = no_value(shown),
            Request::VoicePrompts => j.voice_prompts = no_value(shown),
            Request::VoiceAware => j.voice_aware = no_value(shown),
            Request::Balance => j.balance = no_value(shown),
            Request::Status => j.power_off = no_value(shown),
            Request::Adaptive => j.adaptive_noise_cancelling = no_value(shown),
            Request::Compensation => j.auto_compensation = no_value(shown),
            Request::AutoPlay => j.auto_play = no_value(shown),
            Request::Touch => {
                j.left_touch = no_value(shown);
                j.right_touch = no_value(shown);
            }
            Request::Info
            | Request::Battery
            | Request::Hello
            | Request::SetAdaptive(_)
            | Request::SetCompensation(_)
            | Request::SetAutoPlay(_)
            | Request::SetTouch(..)
            | Request::SetNoiseMode(_)
            | Request::SetAncLevel(_)
            | Request::SetEqualizer(_)
            | Request::SetSpatial(_)
            | Request::SetLowVolumeEq(_)
            | Request::SetVoicePrompts(_)
            | Request::SetVoiceAware(..)
            | Request::SetBalance(_)
            | Request::SetPowerOff(_) => {}
        });
    }

    /// Refuses the change, confirms it at once, or leaves it waiting for its turn.
    fn set(&mut self, setting: Setting, reply: oneshot::Sender<Result<WriteOutcome, ApiError>>) {
        // What already arrived cannot be about this change.
        while let Ok(bytes) = self.rx.try_recv() {
            self.receive(&bytes);
        }
        match self.begin(setting) {
            Ok(Some(setting)) => {
                self.write = Some(Write {
                    setting,
                    sent: None,
                    read_back: None,
                    before: Before::of(setting),
                    reply,
                });
            }
            Ok(None) => {
                let _ = reply.send(Ok(WriteOutcome::Confirmed));
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    /// The change to send, or `None` when the device reported this value already.
    fn begin(&self, setting: Setting) -> Result<Option<JblSetting>, ApiError> {
        let setting = own(setting, self.model)?;
        self.refused_touch(setting)?;
        let Some(request) = set_request(self.model, setting, self.kept) else {
            return Err(not_on_model(setting));
        };
        match encode(self.model, request) {
            Ok(_) => {}
            Err(Refusal::InvalidValue) => {
                return Err(ApiError::InvalidValue {
                    what: feature(setting),
                });
            }
            Err(Refusal::NotOnModel | Refusal::NotListed | Refusal::TooLong) => {
                return Err(not_on_model(setting));
            }
        }
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let now = self.clock.now();
        let name = feature(setting);
        let mut begun = Err(ApiError::StateUnknown { feature: name });
        self.readings(|j| begun = for_setting!(j, setting, |r, v| start(r, v, now, name)));
        Ok(begun?.then_some(setting))
    }

    /// Refuses to replace touch controls that could not be put back, and a set whose modes nobody knows.
    fn refused_touch(&self, setting: JblSetting) -> Result<(), ApiError> {
        let [left, right] = self.kept.touch;
        let (now, set) = match setting {
            JblSetting::LeftTouch(set) => (left, set),
            JblSetting::RightTouch(set) => (right, set),
            JblSetting::NoiseControl(_)
            | JblSetting::NoiseCancellingLevel(_)
            | JblSetting::Equalizer(_)
            | JblSetting::SpatialSound(_)
            | JblSetting::LowVolumeEqualizer(_)
            | JblSetting::VoicePrompts(_)
            | JblSetting::VoiceAware(_)
            | JblSetting::Balance(_)
            | JblSetting::PowerOff(_)
            | JblSetting::AdaptiveNoiseCancelling(_)
            | JblSetting::AutoCompensation(_)
            | JblSetting::AutoPlay(_) => return Ok(()),
        };
        let Some(page) = self.model.touch else {
            return Err(not_on_model(setting));
        };
        let refused = |reason| Err(ApiError::Refused { reason });
        match (set, now.map(TouchKeys::set)) {
            (TouchSet::Other, _) => Err(ApiError::InvalidValue {
                what: feature(setting),
            }),
            (_, None) => Err(ApiError::StateUnknown {
                feature: feature(setting),
            }),
            (_, Some(TouchSet::Other)) => refused(TOUCH_KEPT),
            _ if TouchKeys::of(set, self.kept.touch, page).is_none() => refused(TOUCH_NO_MODES),
            _ => Ok(()),
        }
    }

    /// No report of the value asked for came in time.
    fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        let setting = write.setting;
        self.readings(|j| {
            for_setting!(j, setting, |r, v| fail(r, v));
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
    fn readings(&self, change: impl FnOnce(&mut JblReadings)) {
        self.state.send_modify(|s| {
            if let Some(j) = s.jbl.as_mut() {
                change(j);
            }
        });
    }

    fn now_read(&self) -> Freshness {
        Freshness::Snapshot {
            read_at: self.clock.now(),
        }
    }

    /// The session ends: every value turns stale and no write is left waiting.
    fn finish(&mut self, stop: Stop) {
        let now = self.clock.now();
        let why = match stop {
            Stop::NotThisDevice(why) => Some(why),
            Stop::LinkLost if !self.initialised => Some(NOT_OPENED),
            Stop::LinkLost | Stop::Closed => None,
        };
        self.state.send_modify(|s| {
            s.link = match stop {
                Stop::LinkLost | Stop::NotThisDevice(_) => LinkState::Lost { at: now },
                Stop::Closed => LinkState::NotConnected {
                    last_seen: Some(now),
                },
            };
            s.make_stale(now);
            s.awaiting_first_read = false;
            if let Some(j) = s.jbl.as_mut() {
                j.link_refused = why.map(str::to_owned);
            }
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

/// `wait` after `at`.
fn after(at: Instant, wait: Duration) -> Instant {
    at.checked_add(wait).unwrap_or(at)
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
