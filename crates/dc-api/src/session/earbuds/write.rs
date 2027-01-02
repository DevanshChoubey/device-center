//! Changes in the earbuds session: one at a time, sent once, with [`TIME`] to be confirmed.
//!
//! What confirms a change is the value itself, told after the change went out: a real pair sends it by itself about two
//! seconds later, or as the answer to the question for it (PairFree 67877f47, `docs/soundpeats/PROTOCOL.md` sections 2 and
//! 11). Another value ends nothing, because the old one may still be on its way.

use std::time::Duration;

use dc_core::{Freshness, Reading, Timestamp, WriteState};
use dc_protocol::earbuds::{Choice, Preset, What, carried, guard, readable};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Session, Stage, WAIT};
use crate::earbuds::{Curve, EarbudsSetting, change_refused};
use crate::oppo::{CUSTOM_EQ_CHANGED, CUSTOM_EQ_NOT_SAVED_HERE};
use crate::saved_curves::Curve as Kept;
use crate::session::reading::{time_out, update};
use crate::{ApiError, Setting, WriteOutcome};

/// How long a change may take to be confirmed once it is sent.
const TIME: Duration = Duration::from_secs(10);
/// When the value is first asked for after a change, and how long after that again.
const FIRST_ASK: Duration = Duration::from_secs(1);
const ASK_AGAIN: Duration = Duration::from_secs(3);

/// The change in flight.
#[derive(Debug)]
pub(super) struct Write {
    setting: EarbudsSetting,
    /// For a curve: the mark of the one shown, until the earbuds have said right before the write that they still have it.
    awaiting: Option<Vec<u8>>,
    /// When the curve was asked for, right before the write.
    read_at: Option<Instant>,
    /// The old copy that goes back, where this change is a put back.
    put_back: Option<Vec<u8>>,
    /// When the change went out.
    sent: Option<Instant>,
    /// When the value is asked for next.
    ask_at: Instant,
    due: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

/// The earbuds' one curve of the person's own.
fn kept_curve(mark: Vec<u8>) -> Kept<'static> {
    Kept {
        slot: 0,
        name: "",
        mark,
    }
}

impl Write {
    /// When it next needs attention.
    pub(super) fn next(&self) -> Instant {
        self.ask_at.min(self.due)
    }

    /// Whether the change went out after `at`.
    pub(super) fn is_later_than(&self, at: Instant) -> bool {
        self.sent.or(self.read_at).is_some_and(|sent| sent >= at)
    }
}

fn after(now: Instant, wait: Duration) -> Instant {
    now.checked_add(wait).unwrap_or(now)
}

impl Session {
    /// Refuses the change, or leaves it waiting to be sent.
    pub(super) fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) {
        // What already arrived cannot be about this change.
        while let Ok(bytes) = self.rx.try_recv() {
            self.receive(&bytes);
        }
        if let Setting::Earbuds(EarbudsSetting {
            choice: Choice::Curve(curve),
            what: What::Curve,
        }) = setting
            && readable::form(self.model).is_none()
        {
            self.send_curve(curve, reply);
            return;
        }
        match self.begin(setting) {
            Ok(setting) => {
                // Time for the question in flight, then the change's own.
                let due = after(Instant::now(), WAIT.saturating_mul(2));
                self.write = Some(Write {
                    setting,
                    awaiting: None,
                    read_at: None,
                    put_back: None,
                    sent: None,
                    ask_at: due,
                    due,
                    reply,
                });
                self.read_first(setting);
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    fn begin(&mut self, setting: Setting) -> Result<EarbudsSetting, ApiError> {
        let setting = own(setting, self.model.name)?;
        if self.write.is_some() || self.sending.is_some() {
            return Err(ApiError::WritePending);
        }
        let EarbudsSetting { what, choice } = setting;
        let offer = self.model.offer(what);
        let has = offer.is_some() || (what == What::Curve && readable::form(self.model).is_some());
        if !has {
            return Err(ApiError::FeatureNotOnModel {
                feature: feature(what),
                model: self.model.name,
            });
        }
        let unknown = ApiError::StateUnknown {
            feature: feature(what),
        };
        if self.stage != Stage::Ready {
            return Err(unknown);
        }
        let current = {
            let state = self.state.borrow();
            let reading = state.earbuds.as_ref().and_then(|e| e.get(what));
            reading.and_then(|r| r.value().map(|w| *w.shown()))
        };
        let Some(current) = current else {
            return Err(unknown);
        };
        // The curve is heard only while the custom preset is on, where a model has presets.
        if what == What::Curve && self.preset_other_than_custom() {
            return Err(ApiError::Refused {
                reason: "choose the Custom equalizer preset first; the curve is heard only with it",
            });
        }
        if let Some(reason) = offer.and_then(|offer| change_refused(offer, current)) {
            return Err(ApiError::Refused { reason });
        }
        match self.bytes(setting) {
            Ok(_) => {}
            Err(guard::Refused::NotReadYet) => return Err(unknown),
            Err(guard::Refused::OnlyShown(reason)) => return Err(ApiError::Refused { reason }),
            Err(guard::Refused::Command | guard::Refused::NotOnModel) => {
                return Err(ApiError::InvalidValue {
                    what: feature(what),
                });
            }
        }
        let now = self.clock.now();
        let mut begun = false;
        self.readings(|e| {
            if let Some(reading) = e.get_mut(what) {
                begun = start(reading, choice, now);
            }
        });
        if begun { Ok(setting) } else { Err(unknown) }
    }

    /// Whether the model has a custom preset and the earbuds did not last say that it is on.
    fn preset_other_than_custom(&self) -> bool {
        let custom = Choice::Preset(Preset::Custom);
        let offer = self.model.offer(What::Equalizer);
        if offer.is_none_or(|o| o.byte(custom).is_none()) {
            return false;
        }
        let state = self.state.borrow();
        let reading = state.earbuds.as_ref().and_then(|e| e.get(What::Equalizer));
        reading.and_then(|r| r.value().map(|w| *w.shown())) != Some(custom)
    }

    /// A curve the earbuds say is read right before it is written: they may have another one by now.
    fn read_first(&mut self, setting: EarbudsSetting) {
        if !matches!(setting.choice, Choice::Curve(_)) {
            return;
        }
        let shown = readable::form(self.model)
            .zip(self.told_curve())
            .map(|(form, (_, payload))| form.mark(payload));
        let question = self.question_of(What::Curve);
        if let (Some(shown), Some(question), Some(write)) = (shown, question, self.write.as_mut()) {
            write.awaiting = Some(shown);
            self.queue.retain(|a| *a != question);
            self.queue.push_front(question);
        }
    }

    /// The question for the curve goes out: for a change that waits for it, its answer is the one that counts.
    pub(super) fn curve_asked(&mut self) {
        if let Some(write) = self.write.as_mut()
            && write.awaiting.is_some()
        {
            write.read_at = Some(Instant::now());
        }
    }

    /// The earbuds said their curve, `payload`, while a change waited for it. Where it is not the one shown, nothing is
    /// sent: the new one is kept and shown.
    pub(super) fn read_before_write(&mut self, curve: Curve, payload: &[u8]) {
        let Some(form) = readable::form(self.model) else {
            return;
        };
        let doubtful = self.doubtful;
        let Some(write) = self
            .write
            .as_mut()
            .filter(|w| w.read_at.is_some() && !doubtful)
        else {
            return;
        };
        let Some(shown) = write.awaiting.take() else {
            return;
        };
        let mark = form.mark(payload);
        if mark == shown {
            return;
        }
        let device = self.state.borrow().id;
        if self
            .curves
            .keep(device, &kept_curve(mark.clone()), payload, &mark)
            .is_err()
        {
            debug!(?curve, "the curve changed elsewhere could not be kept yet");
        }
        self.refuse(ApiError::Refused {
            reason: CUSTOM_EQ_CHANGED,
        });
    }

    /// Ends a change of which nothing was sent: the reading is what the earbuds last confirmed.
    pub(super) fn refuse(&mut self, error: ApiError) {
        let Some(write) = self.write.take() else {
            return;
        };
        let what = write.setting.what;
        self.readings(|e| {
            if let Some(Reading::Value { value, .. }) = e.get_mut(what)
                && let WriteState::Pending { last_confirmed, .. } = value
            {
                *value = WriteState::Confirmed(*last_confirmed);
            }
        });
        debug!("change refused before it was sent");
        let _ = write.reply.send(Err(error));
    }

    /// Whether the change in flight still waits for the curve to be read.
    pub(super) fn waits_for_curve(&self) -> bool {
        self.write.as_ref().is_some_and(|w| w.awaiting.is_some())
    }

    /// The bytes of a change that waits to be sent. It is asked for them once.
    pub(super) fn change_to_send(&mut self) -> Option<Vec<u8>> {
        let setting = self
            .write
            .as_ref()
            .filter(|w| w.sent.is_none() && w.awaiting.is_none())?
            .setting;
        let mut put_back = None;
        if let Choice::Curve(curve) = setting.choice
            && readable::form(self.model).is_some()
        {
            put_back = self.put_back_of(curve);
            if !self.keep_before(curve) {
                self.refuse(ApiError::Refused {
                    reason: CUSTOM_EQ_NOT_SAVED_HERE,
                });
                return None;
            }
        }
        let bytes = self.bytes(setting);
        self.sequence = self.sequence.wrapping_add(1);
        let write = self.write.as_mut()?;
        let now = Instant::now();
        write.put_back = put_back;
        write.sent = Some(now);
        write.due = after(now, TIME);
        write.ask_at = after(now, FIRST_ASK);
        bytes.ok()
    }

    /// The bytes of a change, built on what the earbuds last told.
    fn bytes(&self, setting: EarbudsSetting) -> Result<Vec<u8>, guard::Refused> {
        if let Choice::Curve(curve) = setting.choice
            && let Some(ask) = self.question_of(setting.what)
        {
            let told = self.last.iter().find(|f| f.command == ask.command);
            let told = told.ok_or(guard::Refused::NotReadYet)?;
            if let Some(before) = self.put_back_of(curve) {
                return guard::curve_put_back(self.model, &before, self.sequence);
            }
            return guard::curve_change(self.model, &curve, &told.payload, self.sequence);
        }
        let last = carried(self.model, setting.what, setting.choice, &self.last);
        guard::change(
            self.model,
            setting.what,
            setting.choice,
            last,
            self.sequence,
        )
    }

    /// The curve of an answer to the curve's question.
    pub(super) fn curve_of(&self, payload: &[u8]) -> Option<Curve> {
        let form = readable::form(self.model)?;
        let (curve, _) = form.read(form.question().command, payload)?;
        Some(curve)
    }

    /// The old copy kept for these earbuds that can be put back while they hold the answer `payload`.
    pub(super) fn old_copy(&self, payload: &[u8]) -> Option<Vec<u8>> {
        let form = readable::form(self.model)?;
        let device = self.state.borrow().id;
        self.curves.before(device, &kept_curve(form.mark(payload)))
    }

    /// The old copy that a change to `wanted` puts back, if it is one.
    fn put_back_of(&self, wanted: Curve) -> Option<Vec<u8>> {
        let (_, payload) = self.told_curve()?;
        self.old_copy(payload)
            .filter(|old| self.curve_of(old) == Some(wanted))
    }

    /// The curve the earbuds last told, and the answer it was in.
    fn told_curve(&self) -> Option<(Curve, &[u8])> {
        let question = readable::form(self.model)?.question();
        let told = self.last.iter().find(|f| f.command == question.command)?;
        Some((self.curve_of(&told.payload)?, &told.payload))
    }

    /// Before `wanted` is written: the curve the earbuds have is on the disk, or an older one that it came from.
    fn keep_before(&self, wanted: Curve) -> bool {
        let (Some(form), Some((_, payload))) = (readable::form(self.model), self.told_curve())
        else {
            return false;
        };
        let write = match self.put_back_of(wanted) {
            Some(old) => form.put_back(&old),
            None => form.change(&wanted, payload),
        };
        let Some(write) = write else {
            return false;
        };
        let device = self.state.borrow().id;
        let now = kept_curve(form.mark(payload));
        self.curves
            .keep(device, &now, payload, &form.mark_of_write(&write.payload))
            .is_ok()
    }

    /// A change of the curve was confirmed by `payload`: what the earbuds say now is this app's.
    pub(super) fn keep_as_left(&self, payload: &[u8]) {
        let Some(form) = readable::form(self.model) else {
            return;
        };
        let device = self.state.borrow().id;
        if self.curves.left(device, 0, form.mark(payload)).is_err() {
            debug!("what the earbuds say after the change could not be kept");
        }
    }

    /// Whether a put back is in flight and `payload`, which reads as the curve asked for, does not have its bytes.
    pub(super) fn not_put_back(&self, told: Curve, payload: &[u8]) -> bool {
        let Some(write) = &self.write else {
            return false;
        };
        let (Some(old), Some(form)) = (&write.put_back, readable::form(self.model)) else {
            return false;
        };
        write.setting.choice == Choice::Curve(told) && !form.same_gains(payload, old)
    }

    /// Whether `choice` is what the change in flight asked for, and the change went out.
    pub(super) fn confirms(&self, what: What, choice: Choice) -> bool {
        self.write
            .as_ref()
            .is_some_and(|w| w.sent.is_some() && w.setting == EarbudsSetting { what, choice })
            && !self.doubtful
    }

    /// An answer to `command` came that may be from before the change in flight: if it is about the same setting, the value is
    /// asked for again at once.
    pub(super) fn ask_once_more(&mut self, command: u16) {
        // Also a change that is not sent yet and waits for its curve: it would wait for an answer that has come.
        let waiting =
            |w: &&Write| w.sent.is_some() || (w.awaiting.is_some() && w.read_at.is_some());
        let Some(write) = self.write.as_ref().filter(waiting) else {
            return;
        };
        let what = write.setting.what;
        let asked = self.question_of(what).filter(|a| a.command == command);
        let Some(write) = self.write.as_mut() else {
            return;
        };
        if let Some(ask) = asked {
            write.ask_at = after(Instant::now(), ASK_AGAIN);
            self.queue.retain(|a| *a != ask);
            self.queue.push_front(ask);
        }
    }

    /// Asks for the value, or ends a change that had its time.
    pub(super) fn write_timer(&mut self, now: Instant) {
        let Some(what) = self.write.as_ref().map(|w| w.setting.what) else {
            return;
        };
        let question = self.question_of(what);
        let Some(write) = self.write.as_mut() else {
            return;
        };
        if write.due <= now {
            if write.awaiting.is_some() {
                self.refuse(ApiError::StateUnknown {
                    feature: feature(what),
                });
                return;
            }
            self.not_confirmed();
            return;
        }
        if write.ask_at <= now {
            write.ask_at = after(now, ASK_AGAIN);
            if let Some(ask) = question {
                self.queue.retain(|a| *a != ask);
                self.queue.push_front(ask);
            }
        }
    }

    /// The change in flight, if any, was not confirmed. One that was not sent yet never will be.
    pub(super) fn not_confirmed(&mut self) {
        let Some(what) = self.write.as_ref().map(|w| w.setting.what) else {
            return;
        };
        self.readings(|e| {
            if let Some(reading) = e.get_mut(what) {
                update(reading, time_out);
            }
        });
        self.conclude(WriteOutcome::NotConfirmed);
    }

    pub(super) fn conclude(&mut self, outcome: WriteOutcome) {
        if let Some(write) = self.write.take() {
            debug!(?outcome, "write finished");
            let _ = write.reply.send(Ok(outcome));
        }
    }
}

/// The feature in an [`ApiError`].
const fn feature(what: What) -> &'static str {
    match what {
        What::Noise => "noise control",
        What::Cancelling => "kind of noise cancelling",
        What::Ambient => "kind of transparency",
        What::GameMode => "game mode",
        What::MovieMode => "movie mode",
        What::SpatialAudio => "spatial audio",
        What::DynamicEq => "dynamic equalizer",
        What::Bass => "bass boost",
        What::TwoDevices => "setting for two devices",
        What::InEar => "in-ear detection",
        What::Touch => "touch controls",
        What::Microphone => "microphone",
        What::AutoOff => "automatic power off",
        What::Equalizer => "equalizer preset",
        What::Curve => "equalizer of your own",
        What::Connection => "connection",
        What::TakenOut => "setting for taking an earbud out",
        What::AdaptiveCancelling => "adaptive noise cancelling",
        What::Delay => "audio delay",
        What::WindNoise => "wind noise reduction",
        What::AdaptiveSound => "Adaptive Sound",
        What::Loudness => "loudness compensation",
        What::BassLevel => "bass",
        What::Sharing => "sharing detection",
        What::Alerts | What::AlertBaby | What::AlertDog | What::AlertSiren => "attention alerts",
        What::OneEarbud => "noise cancelling with one earbud",
        What::CaseTones => "case sounds",
        What::VoiceAware => "VoiceAware",
        What::Prompts => "voice prompts",
        What::CallNoise => "microphone noise reduction in calls",
        What::Mistouch => "ignoring touches while fitting",
        What::HoldVolume => "holding to change the volume",
        What::SwapSides => "wearing either side",
        What::DropAlert => "drop alert",
        What::OneEarStereo => "one-earbud stereo",
        What::ButtonSounds => "button sounds",
        What::BusyLight => "busy light",
        What::RefuseCalls => "refusing calls",
        What::MuteReminder => "mute reminder",
        What::LiftToMute => "lift to mute",
        What::Key(_) => "gesture",
    }
}

/// The setting, if it is one of ours.
fn own(setting: Setting, model: &'static str) -> Result<EarbudsSetting, ApiError> {
    let feature = match setting {
        Setting::Earbuds(setting) => return Ok(setting),
        Setting::Listening(_)
        | Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::Listed(..)
        | Setting::TenBandEqBands(_)
        | Setting::TenBandEqPreset(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Dsee(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_) => "Sony headphone settings",
        Setting::Galaxy(_)
        | Setting::Airpods(_)
        | Setting::Huawei(_)
        | Setting::Edifier(_)
        | Setting::Jbl(_)
        | Setting::Jabra(_)
        | Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_)
        | Setting::Vivo(_)
        | Setting::Sennheiser(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel { feature, model })
}

/// Marks the reading as waiting for `want`, if the earbuds reported a value on this link.
fn start<T: Clone>(reading: &mut Reading<WriteState<T>>, want: T, now: Timestamp) -> bool {
    match reading {
        Reading::Value {
            value,
            freshness: Freshness::Live { .. } | Freshness::Snapshot { .. },
        } => match value.clone().request(want, now) {
            Ok(pending) => {
                *value = pending;
                true
            }
            Err(_) => false,
        },
        Reading::Value {
            freshness: Freshness::Stale { .. },
            ..
        }
        | Reading::Unsupported { .. }
        | Reading::Error(_) => false,
    }
}
