// What confirms each change is derived-doc, read 2026-12-21: Kindleshard/unofficial-jabra-elite-8-active
// `tools/verify_writes.py` and `jabra-protocol-notes.md` L132-L203 (cb19218), values read back after
// the change on a real Elite 8 Active. The code is ours.

//! Writes in the Jabra session, and the settings they change: one at a time, sent once, with 5 s to
//! be confirmed.
//!
//! A change is confirmed only by reading the value back: an acknowledgement says that the earbuds
//! took the request, and the event that follows can still carry the old value. The read-back is
//! asked after the acknowledgement, and again a second after an answer with another value. A
//! refused or unanswered change ends as not confirmed, and nothing more of it is sent.
//!
//! An equalizer preset or own curve is two changes, the equalizer turned on and then the curve. Only the curve
//! can be read back. An Elite 10 that refuses the first is sent the curve all the same, because a real
//! one took the curve alone (undone37/EarCtl, 8ea6751); what is read back still decides. Earbuds that say their own bands
//! (`dc_protocol::jabra::gaia`) take the gains in one change.

use std::collections::BTreeMap;
use std::time::Duration;

use dc_core::{Freshness, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::jabra::bands::Bands;
use dc_protocol::jabra::extra::{Extra, Unknown};
use dc_protocol::jabra::messages::{
    Equalizer, HearThroughLevel, NoiseMode, Request, Switch, gains_fit,
};
use tokio::sync::oneshot;
use tokio::time::Instant;
use tracing::debug;

use super::{Failure, Identity, Session};
use crate::jabra::{
    JabraFeature, JabraReadings, JabraSetting, MODE_NOT_SEEN, OTHER_CURVE, change_refused,
};
use crate::session::reading::{observe, time_out, update};
use crate::{ApiError, REPLY_WAIT, Setting, WriteOutcome};

/// How long after an answer with another value the value is asked for again.
const ASK_AGAIN: Duration = Duration::from_secs(1);

/// The write in flight.
#[derive(Debug)]
pub(super) struct Write {
    setting: JabraSetting,
    stage: Stage,
    due: Instant,
    reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// This change waits for the request in flight.
    Queued(Request),
    /// This change is sent.
    Sent(Request),
    /// The read-back is asked for, or waits to be.
    Asking,
    /// The read-back is asked for again at this time.
    AskAt(Instant),
}

impl Write {
    /// When it next needs attention.
    pub(super) fn next(&self) -> Instant {
        match self.stage {
            Stage::AskAt(at) => at.min(self.due),
            Stage::Queued(_) | Stage::Sent(_) | Stage::Asking => self.due,
        }
    }

    const fn read_back(&self) -> Request {
        match self.setting {
            JabraSetting::NoiseMode(_) => Request::Mode,
            JabraSetting::HearThroughLevel(_) => Request::Level,
            JabraSetting::Equalizer(_) | JabraSetting::Curve(_) => Request::Equalizer,
            JabraSetting::Switch(switch, _) => Request::Switch(switch),
            JabraSetting::Extra(extra, _) => Request::Extra(extra),
        }
    }
}

/// The gains a change of the equalizer asks for, on earbuds that say their bands.
fn gains(setting: JabraSetting, bands: Bands) -> Option<[i16; 5]> {
    match setting {
        JabraSetting::Equalizer(preset) => Some(bands.preset(preset)),
        JabraSetting::Curve(gains) => Some(gains),
        JabraSetting::NoiseMode(_)
        | JabraSetting::HearThroughLevel(_)
        | JabraSetting::Switch(..)
        | JabraSetting::Extra(..) => None,
    }
}

/// The first request of a change.
fn first(setting: JabraSetting, kept: &BTreeMap<Extra, u8>, bands: Option<Bands>) -> Request {
    if let Some((bands, gains)) = bands.and_then(|b| gains(setting, b).map(|g| (b, g))) {
        return Request::SetGains(bands, gains);
    }
    match setting {
        JabraSetting::NoiseMode(mode) => Request::SetMode(mode),
        JabraSetting::HearThroughLevel(level) => Request::SetLevel(level),
        JabraSetting::Equalizer(_) | JabraSetting::Curve(_) => Request::EqualizerOn,
        JabraSetting::Switch(switch, on) => Request::SetSwitch(switch, on),
        JabraSetting::Extra(extra, place) => Request::SetExtra {
            extra,
            place,
            kept: kept.get(&extra).copied(),
        },
    }
}

/// The request after `done`, if the change has another.
const fn after(setting: JabraSetting, done: Request) -> Option<Request> {
    match (setting, done) {
        (JabraSetting::Equalizer(preset), Request::EqualizerOn) => {
            Some(Request::SetEqualizer(preset))
        }
        (JabraSetting::Curve(gains), Request::EqualizerOn) => Some(Request::SetCurve(gains)),
        (
            JabraSetting::NoiseMode(_)
            | JabraSetting::HearThroughLevel(_)
            | JabraSetting::Equalizer(_)
            | JabraSetting::Curve(_)
            | JabraSetting::Switch(..)
            | JabraSetting::Extra(..),
            _,
        ) => None,
    }
}

/// What an answer meant for the write in flight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Verdict {
    /// The write is not about this setting.
    NotOurs,
    /// The write still waits.
    Waiting,
    /// The read-back has the value asked for.
    Confirmed,
}

impl Session {
    /// Refuses the change, or queues it and leaves it waiting.
    pub(super) fn set(
        &mut self,
        setting: Setting,
        reply: oneshot::Sender<Result<WriteOutcome, ApiError>>,
    ) {
        // What already arrived cannot be about this change.
        while let Ok(bytes) = self.rx.try_recv() {
            self.receive(&bytes);
        }
        match self.begin(setting) {
            Ok(setting) => {
                let request = first(setting, &self.kept, self.bands);
                self.queue.push_front(request);
                self.write = Some(Write {
                    setting,
                    stage: Stage::Queued(request),
                    due: queued_until(),
                    reply,
                });
            }
            Err(error) => {
                let _ = reply.send(Err(error));
            }
        }
    }

    fn begin(&mut self, setting: Setting) -> Result<JabraSetting, ApiError> {
        let setting = own(setting, self.model.name)?;
        if self.write.is_some() {
            return Err(ApiError::WritePending);
        }
        let feature = setting.feature();
        if let Some(reason) = change_refused(self.model, feature) {
            return Err(ApiError::NotSupported { reason });
        }
        if let JabraSetting::NoiseMode(mode) = setting
            && !self.model.modes().contains(&mode)
        {
            return Err(ApiError::NotSupported {
                reason: MODE_NOT_SEEN,
            });
        }
        if let JabraSetting::Extra(extra, place) = setting
            && place >= extra.places()
        {
            return Err(ApiError::InvalidValue { what: "setting" });
        }
        if let JabraSetting::Curve(gains) = setting
            && !self
                .bands
                .map_or_else(|| gains_fit(gains), |bands| bands.fits(gains))
        {
            return Err(ApiError::InvalidValue { what: "gain" });
        }
        let now = self.clock.now();
        let bands = self.bands;
        let mut begun = false;
        if self.identity == Identity::Confirmed {
            self.readings(|j| {
                begun = match setting {
                    JabraSetting::NoiseMode(mode) => start(&mut j.noise_mode, mode, now),
                    JabraSetting::HearThroughLevel(l) => start(&mut j.hear_through_level, l, now),
                    JabraSetting::Equalizer(preset) => {
                        start(&mut j.equalizer, Equalizer::Preset(preset), now)
                    }
                    JabraSetting::Curve(gains) => start(&mut j.equalizer, curve(bands, gains), now),
                    JabraSetting::Switch(switch, on) => start(j.switch_mut(switch), on, now),
                    JabraSetting::Extra(extra, place) => j
                        .extras
                        .get_mut(&extra)
                        .is_some_and(|reading| start(reading, place, now)),
                };
            });
        }
        if begun {
            Ok(setting)
        } else {
            Err(ApiError::StateUnknown {
                feature: feature.name(),
            })
        }
    }

    /// `request` went out.
    pub(super) fn sent(&mut self, request: Request) {
        if let Some(write) = self.write.as_mut()
            && write.stage == Stage::Queued(request)
        {
            write.stage = Stage::Sent(request);
            let now = Instant::now();
            write.due = now.checked_add(REPLY_WAIT).unwrap_or(now);
        }
    }

    /// Asks for the read-back first.
    fn ask_back(&mut self) {
        if let Some(write) = self.write.as_mut() {
            write.stage = Stage::Asking;
            self.queue.push_front(write.read_back());
        }
    }

    /// The device took `request` (which does not say that it made the change).
    pub(super) fn acknowledged(&mut self, request: Request) {
        let Some(write) = self
            .write
            .as_ref()
            .filter(|w| w.stage == Stage::Sent(request))
        else {
            return;
        };
        if let Some(next) = after(write.setting, request) {
            self.go_on(next);
        } else {
            self.ask_back();
        }
    }

    /// Sends `next`, another request of the same change.
    fn go_on(&mut self, next: Request) {
        if let Some(write) = self.write.as_mut() {
            write.stage = Stage::Queued(next);
            write.due = queued_until();
            self.queue.push_front(next);
        }
    }

    fn ask_again(&mut self) {
        if let Some(write) = self.write.as_mut() {
            let now = Instant::now();
            write.stage = Stage::AskAt(now.checked_add(ASK_AGAIN).unwrap_or(write.due));
        }
    }

    /// `request` was refused or went unanswered. Returns whether the write took it.
    pub(super) fn failed_during_write(&mut self, request: Request, failure: Failure) -> bool {
        let Some(write) = &self.write else {
            return false;
        };
        if write.stage == Stage::Sent(request) {
            let next = match failure {
                Failure::Refused(_) if self.model.takes_curve_alone() => {
                    after(write.setting, request)
                }
                Failure::Refused(_) | Failure::NoReply => None,
            };
            match next {
                Some(next) => self.go_on(next),
                None => self.not_confirmed(),
            }
            return true;
        }
        if write.stage == Stage::Asking && request == write.read_back() {
            self.ask_again();
            return true;
        }
        false
    }

    /// The setting `request` asks for has no value we know. A change waiting for it asks again;
    /// otherwise the reading says `why`.
    pub(super) fn unread(&mut self, request: Request, why: ReadError) {
        if self.verdict(request, false) != Verdict::NotOurs {
            return;
        }
        self.readings(|j| match request {
            Request::Mode => j.noise_mode = Reading::Error(why),
            Request::Level => j.hear_through_level = Reading::Error(why),
            Request::Equalizer => j.equalizer = Reading::Error(why),
            Request::Switch(switch) => *j.switch_mut(switch) = Reading::Error(why),
            Request::Extra(extra) => {
                j.extras.insert(extra, Reading::Error(why));
            }
            Request::ProductId
            | Request::Features
            | Request::Reports(_)
            | Request::HighestLevel
            | Request::Firmware
            | Request::Subscribe
            | Request::Battery
            | Request::SetSwitch(..)
            | Request::SetExtra { .. }
            | Request::SetMode(_)
            | Request::SetLevel(_)
            | Request::EqualizerOn
            | Request::HighestGains
            | Request::SetGains(..)
            | Request::SetEqualizer(_)
            | Request::SetCurve(_) => {}
        });
    }

    /// The device said its noise mode.
    pub(super) fn mode(&mut self, mode: Result<NoiseMode, u8>, freshness: Freshness) {
        let wanted = matches!(
            self.write.as_ref().map(|w| w.setting),
            Some(JabraSetting::NoiseMode(want)) if mode == Ok(want)
        );
        match mode {
            Ok(value) => self.known(Request::Mode, wanted, value, freshness, |j| {
                &mut j.noise_mode
            }),
            Err(raw) => self.unread(Request::Mode, invalid("noise mode", raw)),
        }
    }

    /// The device said its `HearThrough` level.
    pub(super) fn level(&mut self, level: Result<HearThroughLevel, u8>, freshness: Freshness) {
        let wanted = matches!(
            self.write.as_ref().map(|w| w.setting),
            Some(JabraSetting::HearThroughLevel(want)) if level == Ok(want)
        );
        match level {
            Ok(value) => self.known(Request::Level, wanted, value, freshness, |j| {
                &mut j.hear_through_level
            }),
            Err(raw) => self.unread(Request::Level, invalid("HearThrough level", raw)),
        }
    }

    /// The device said its equalizer curve.
    pub(super) fn equalizer(&mut self, curve: Equalizer, freshness: Freshness) {
        let wanted = matches!(
            self.write.as_ref().map(|w| w.setting),
            Some(JabraSetting::Equalizer(want)) if curve == Equalizer::Preset(want)
        ) || matches!(
            self.write.as_ref().map(|w| w.setting),
            Some(JabraSetting::Curve(want)) if curve == self::curve(self.bands, want)
        );
        self.known(Request::Equalizer, wanted, curve, freshness, |j| {
            &mut j.equalizer
        });
    }

    /// The device said its bands and their gains.
    pub(super) fn bands(&mut self, hertz: [u16; 5], gains: [i16; 5], freshness: Freshness) {
        let bands = self.highest_gains.and_then(|most| Bands::new(hertz, most));
        let Some(bands) = bands else {
            self.other_curve();
            return;
        };
        self.bands = Some(bands);
        self.readings(|j| j.equalizer_bands = Some(bands));
        self.equalizer(bands.curve(gains), freshness);
    }

    /// The device has an equalizer this app does not know.
    pub(super) fn other_curve(&mut self) {
        if self.verdict(Request::Equalizer, false) == Verdict::NotOurs {
            self.bands = None;
            self.readings(|j| {
                j.equalizer_bands = None;
                j.equalizer = Reading::Unsupported {
                    reason: OTHER_CURVE.to_owned(),
                };
            });
        }
    }

    /// The device said an on/off setting.
    pub(super) fn switch(&mut self, switch: Switch, on: Result<bool, u8>, freshness: Freshness) {
        let wanted = matches!(
            self.write.as_ref().map(|w| w.setting),
            Some(JabraSetting::Switch(which, want)) if which == switch && on == Ok(want)
        );
        let request = Request::Switch(switch);
        match on {
            Ok(value) => self.known(request, wanted, value, freshness, |j| j.switch_mut(switch)),
            Err(raw) => self.unread(request, invalid(JabraFeature::Switch(switch).name(), raw)),
        }
    }

    /// The device said a setting with a few fixed values. `last` is what a setting that keeps a byte needs when it is
    /// turned off.
    pub(super) fn extra(
        &mut self,
        extra: Extra,
        place: Result<u8, Unknown>,
        last: Option<u8>,
        freshness: Freshness,
    ) {
        self.kept.remove(&extra);
        if let Some(byte) = last.filter(|_| place.is_ok() && extra.keeps_a_byte()) {
            self.kept.insert(extra, byte);
        }
        let wanted = matches!(
            self.write.as_ref().map(|w| w.setting),
            Some(JabraSetting::Extra(which, want)) if which == extra && place == Ok(want)
        );
        let request = Request::Extra(extra);
        match place {
            Ok(value) => self.known(request, wanted, value, freshness, |j| {
                j.extras
                    .entry(extra)
                    .or_insert(Reading::Error(ReadError::NotReadYet))
            }),
            Err(Unknown::Value(raw)) => self.unread(request, invalid("setting", raw)),
            Err(Unknown::Length(len)) => self.unread(
                request,
                ReadError::InvalidValue {
                    what: "setting length",
                    raw: u32::try_from(len).unwrap_or(u32::MAX),
                },
            ),
        }
    }

    /// The device answered `question` with `value`: the reading takes it, and it may confirm the
    /// write in flight.
    fn known<T: Clone + PartialEq>(
        &mut self,
        question: Request,
        wanted: bool,
        value: T,
        freshness: Freshness,
        field: impl FnOnce(&mut JabraReadings) -> &mut Reading<WriteState<T>>,
    ) {
        let verdict = self.verdict(question, wanted);
        self.readings(|j| match verdict {
            Verdict::NotOurs | Verdict::Confirmed => observe(field(j), value, freshness),
            Verdict::Waiting => keep_pending(field(j), value, freshness),
        });
        if verdict == Verdict::Confirmed {
            self.conclude(WriteOutcome::Confirmed);
        }
    }

    /// What the answer to `question` means for the write in flight. Only the answer to its
    /// read-back can confirm it; any other value there is asked for again.
    fn verdict(&mut self, question: Request, wanted: bool) -> Verdict {
        let Some(write) = self.write.as_mut().filter(|w| w.read_back() == question) else {
            return Verdict::NotOurs;
        };
        if write.stage != Stage::Asking {
            return Verdict::Waiting;
        }
        if wanted && !self.doubtful {
            return Verdict::Confirmed;
        }
        self.ask_again();
        Verdict::Waiting
    }

    /// Whether `request` is the change in flight, whose answer says nothing about a value.
    pub(super) fn is_change(&self, request: Request) -> bool {
        self.write
            .as_ref()
            .is_some_and(|w| w.stage == Stage::Sent(request))
    }

    /// Whether the write in flight waits for the answer to `question`, which it asks again itself.
    pub(super) fn reads_back(&self, question: Request) -> bool {
        self.write
            .as_ref()
            .is_some_and(|w| w.read_back() == question)
    }

    /// Asks again, or ends a write that had its time.
    pub(super) fn write_timer(&mut self, now: Instant) {
        let Some(write) = &self.write else {
            return;
        };
        if write.due <= now {
            self.not_confirmed();
            return;
        }
        if let Stage::AskAt(at) = write.stage
            && at <= now
        {
            self.ask_back();
        }
    }

    /// The write in flight, if any, was not confirmed. A change not sent yet never will be.
    pub(super) fn not_confirmed(&mut self) {
        let Some(write) = &self.write else {
            return;
        };
        let setting = write.setting;
        let waiting = match write.stage {
            Stage::Queued(request) => Some(request),
            Stage::Asking => Some(write.read_back()),
            Stage::Sent(_) | Stage::AskAt(_) => None,
        };
        if let Some(at) = self.queue.iter().position(|r| Some(*r) == waiting) {
            self.queue.remove(at);
        }
        self.readings(|j| match setting {
            JabraSetting::NoiseMode(_) => give_up(&mut j.noise_mode),
            JabraSetting::HearThroughLevel(_) => give_up(&mut j.hear_through_level),
            JabraSetting::Equalizer(_) | JabraSetting::Curve(_) => give_up(&mut j.equalizer),
            JabraSetting::Switch(switch, _) => give_up(j.switch_mut(switch)),
            JabraSetting::Extra(extra, _) => {
                if let Some(reading) = j.extras.get_mut(&extra) {
                    give_up(reading);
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
}

/// Until when a queued change may wait: for the request in flight, then for its own answer.
fn queued_until() -> Instant {
    let now = Instant::now();
    now.checked_add(REPLY_WAIT.saturating_mul(2)).unwrap_or(now)
}

fn invalid(what: &'static str, raw: u8) -> ReadError {
    ReadError::InvalidValue {
        what,
        raw: u32::from(raw),
    }
}

/// The setting, if it is one of ours.
fn own(setting: Setting, model: &'static str) -> Result<JabraSetting, ApiError> {
    let feature = match setting {
        Setting::Jabra(setting) => return Ok(setting),
        Setting::Listening(_)
        | Setting::EqPreset(_)
        | Setting::EqBands(_)
        | Setting::TenBandEqBands(_)
        | Setting::TenBandEqPreset(_)
        | Setting::SpeakToChat(_)
        | Setting::SpeakToChatConfig(_)
        | Setting::TouchFunctions(_)
        | Setting::NcCycle(_)
        | Setting::Listed(..)
        | Setting::Dsee(_)
        | Setting::PauseWhenTakenOff(_)
        | Setting::AutoPowerOff(_)
        | Setting::VoiceNotifications(_) => "Sony headphone settings",
        Setting::Galaxy(_)
        | Setting::Pixel(_)
        | Setting::Nothing(_)
        | Setting::Soundcore(_)
        | Setting::Bose(_)
        | Setting::Gfps(_)
        | Setting::Oppo(_)
        | Setting::Cambridge(_)
        | Setting::Xiaomi(_)
        | Setting::Sennheiser(_)
        | Setting::Airpods(_)
        | Setting::Edifier(_)
        | Setting::Vivo(_)
        | Setting::Earbuds(_)
        | Setting::Jbl(_)
        | Setting::Huawei(_) => "settings of another brand",
    };
    Err(ApiError::FeatureNotOnModel { feature, model })
}

/// The curve with these gains: a preset, if it is one of these bands.
fn curve(bands: Option<Bands>, gains: [i16; 5]) -> Equalizer {
    bands.map_or_else(|| Equalizer::of(gains), |bands| bands.curve(gains))
}

/// Marks the reading as waiting for `want`, if the device reported a value on this link.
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

/// The device reported `reported`, and the write keeps waiting.
fn keep_pending<T>(reading: &mut Reading<WriteState<T>>, reported: T, now: Freshness) {
    if let Reading::Value {
        value: WriteState::Pending { last_confirmed, .. },
        freshness,
    } = reading
    {
        *last_confirmed = reported;
        *freshness = now;
    }
}

/// The write ended without its value: not confirmed, with the value the device reported last.
fn give_up<T>(reading: &mut Reading<WriteState<T>>) {
    update(reading, time_out);
}
