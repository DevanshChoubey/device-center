//! Reading and changing one headset over its dongle.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dc_core::{Clock, Freshness, LinkState, ReadError, Reading, Timestamp, WriteState};
use dc_protocol::headsets::guard::inzone::Noise;
use dc_protocol::headsets::guard::logitech::Zone;
use dc_protocol::headsets::guard::nova::{NO_WAY_BACK, Versions, is_five};
use dc_protocol::headsets::guard::{
    FEATURE_ADC, FEATURE_BATTERY, FEATURE_BRIDGE, FEATURE_SIDETONE, FEATURE_TIMER, FEATURE_VOICE,
    Feature, Frame, Refusal, Request, encode,
};
use dc_protocol::headsets::guard::{only_shown, voice_prompts};
use dc_protocol::headsets::hidpp::{self, Reply};
use dc_protocol::headsets::hyperx::{cloud_alpha, cloud_three, cloud_three_wireless, cloud_two};
use dc_protocol::headsets::models::{Extra, Family, LinuxRule, Model, Offer};
use dc_protocol::headsets::{
    Balance, BatteryReport, Charge as ReportedCharge, Invalid, arctis, arctis_nine, centurion,
    corsair, nova, nova_pro,
};
use dc_transport::hid::{Dongle, HidBus, HidError, HidLink};

use super::{
    HeadsetSetting, HeadsetSnapshot, HeadsetState, NO_TIMER, battery_reading, invalid, unsupported,
};
use crate::session::reading::{fail, observe, update};
use crate::{ApiError, WriteOutcome};

mod astro;
mod equalizer;
mod inzone;
mod later;
mod logitech;
mod maxwell;
mod nine;
mod nova_more;
mod razer;
mod razer_listening;
mod razer_pa;
mod razer_tells;
mod razer_x;
mod trial;
mod visit;

pub(super) use visit::visited;

/// The longest single wait, so that stopping is prompt (rule D4).
const SLICE: Duration = Duration::from_millis(100);
/// How many slices without a report before a question counts as not answered (2 s).
const REPLY_SLICES: u32 = 20;
/// `SteelSeries`: the firmware ignores every command for 1.5 s after a save
/// (Arctis-Sound-Manager 4da851b, `nova_7_perc_battery.yaml`, `device_init`).
const SAVE_SLICES: u32 = 16;
/// Reports that are no answer, before we stop listening for one.
const OTHER_REPORTS: u32 = 64;

/// The headset answered a change with an error.
const DECLINED: &str = "the headset refused the change; it may be switched off";
/// Why a setting is missing on a headset although its model has it.
pub(super) const NOT_THERE: &str = "this headset's firmware does not have it";

/// The features of HID++ headsets, once found; they do not change while the dongle is plugged in.
#[derive(Debug, Clone, Default)]
pub(super) struct Features {
    adc: Option<Feature>,
    sidetone: Option<Feature>,
    /// Of a PRO X 2: its power-off timer. Its battery is in `adc`.
    timer: Option<Feature>,
    /// Whose remote mode it is, of a Razer headset that needs it.
    mode: razer_pa::Mode,
    /// The equalizer of a Logitech headset, and the frequencies of its bands.
    equalizer: Option<Feature>,
    hertz: [u16; 10],
    /// It has none that is known here.
    no_equalizer: bool,
    /// Its lights, and what each zone can show.
    lights: Option<Feature>,
    zones: [Option<(Extra, Zone)>; 2],
    /// It has none that says what it shows.
    no_lights: bool,
    /// Of a later Logitech headset: the gain of its microphone, and its noise reduction.
    gain: Option<Feature>,
    noise: Option<Feature>,
    /// An equalizer was changed, and the headset was not yet told to keep it ([`Session::keep`]).
    pub(super) unsaved: bool,
    /// Of a Nova 5.
    pub(super) five: Five,
}

/// What a trial is about on a Nova 5.
#[derive(Debug, Clone, Default)]
pub(super) struct Five {
    /// Its firmware, once it was asked for.
    pub(super) versions: Option<Versions>,
    /// A person opened its equalizer for Bluetooth.
    pub(super) opened: bool,
}

/// What a session works with.
pub(super) struct Session<'a> {
    pub(super) bus: &'a dyn HidBus,
    pub(super) dongle: &'a Dongle,
    pub(super) clock: &'a Clock,
    pub(super) stop: &'a AtomicBool,
}

/// Why a question has no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Fault {
    /// The dongle says that the headset is off.
    Off,
    /// The headset refused the question or the change.
    Declined,
    /// Nothing answered.
    NoReply,
    /// The answer has a value outside its range.
    Invalid(Invalid),
    /// The headset does not have it.
    Missing,
    /// The dongle could not be used.
    Hid(HidError),
    /// The guard refused the question, or the service is stopping.
    Refused,
    /// A change moved something beside what was asked for; whether the old values are back.
    ChangedMore {
        /// They were read again.
        put_back: bool,
    },
}

impl From<HidError> for Fault {
    fn from(e: HidError) -> Self {
        Self::Hid(e)
    }
}

impl From<Refusal> for Fault {
    fn from(refusal: Refusal) -> Self {
        // Only what the model's row offers is asked, so this is a fault of ours, never of the user.
        tracing::warn!(%refusal, "the headset guard refused a request");
        Self::Refused
    }
}

/// An open dongle.
struct Talk<'a> {
    link: Box<dyn HidLink>,
    model: &'static Model,
    stop: &'a AtomicBool,
    /// A change was sent: from here on the headset may have taken it.
    sent: bool,
    /// It was told to keep what it has.
    kept: bool,
    /// The number of the last question, for a headset that gives its answers the same.
    tid: u16,
    /// Noise control as it was read, until something is changed.
    noise: Option<Noise>,
    /// Remote mode was on already, and is left to whoever switched it on.
    left_on: bool,
    /// What was heard in this round of reading.
    said: Said,
}

/// What was heard while a dongle is open, so that nothing is asked for twice.
#[derive(Debug, Default)]
struct Said {
    /// The answers of a Nova headset since the last look at whether it is on.
    heard: Vec<Vec<u8>>,
    /// The questions of a Nova headset that had no answer, by command and number: not asked again meanwhile.
    silent: Vec<(u8, Option<u8>)>,
    /// The frequency of the band that was read last, where the headset says it.
    hertz: Option<u16>,
    /// An Arctis 9 has the known firmware.
    nine_known: bool,
    /// The gains that were read, until one is changed: of an Arctis 9, a G933 or a `BlackShark` V3 X, and a PRO X 2.
    nine_gains: Option<[u8; 10]>,
    gains: Option<[i8; 10]>,
    few_gains: Option<[i8; 5]>,
    /// The same of a later Logitech headset.
    bands: Option<dc_protocol::headsets::guard::addressed::Bands>,
}

impl Talk<'_> {
    fn send(&mut self, request: Request, feature: Option<Feature>) -> Result<(), Fault> {
        let frame = encode(self.model, request, feature)?;
        self.sent |= matches!(request, Request::SetSidetone(_) | Request::SetPowerOff(_));
        self.link.write(&frame)?;
        self.kept |= request == Request::Save;
        Ok(())
    }

    /// Writes `request` and returns the first report `answer` takes.
    fn ask<T>(
        &mut self,
        request: Request,
        feature: Option<Feature>,
        answer: impl Fn(&[u8]) -> Option<Result<T, Fault>>,
    ) -> Result<T, Fault> {
        self.send(request, feature)?;
        let answer = self.hear(REPLY_SLICES, answer);
        if self.is_nova() && matches!(answer, Err(Fault::NoReply)) {
            self.note_silence(request);
        }
        answer
    }

    /// Waits for a report `answer` takes.
    fn hear<T>(
        &mut self,
        slices: u32,
        answer: impl Fn(&[u8]) -> Option<Result<T, Fault>>,
    ) -> Result<T, Fault> {
        let (mut quiet, mut others) = (0u32, 0u32);
        while quiet < slices && others < OTHER_REPORTS {
            if self.stop.load(Ordering::Relaxed) {
                return Err(Fault::Refused);
            }
            match self.link.read(SLICE)? {
                Some(report) => match answer(&report) {
                    Some(result) => {
                        if self.is_nova() {
                            self.said.heard.push(report);
                        }
                        return result;
                    }
                    None => others = others.saturating_add(1),
                },
                None => quiet = quiet.saturating_add(1),
            }
        }
        Err(Fault::NoReply)
    }

    /// Lets time pass; reports that come meanwhile are dropped.
    fn pause(&mut self, slices: u32) -> Result<(), Fault> {
        match self.hear::<()>(slices, |_| None) {
            Ok(()) | Err(Fault::NoReply) => Ok(()),
            Err(fault) => Err(fault),
        }
    }

    /// A HID++ question about a feature: its parameters. The dongle of a headset that is off refuses
    /// the questions for a feature and for the battery, which every such headset answers when it is on.
    fn call<T>(
        &mut self,
        request: Request,
        feature: Option<Feature>,
        function: u8,
        read: impl Fn(&[u8]) -> Result<T, Fault>,
    ) -> Result<T, Fault> {
        let index = feature.map_or(0, |f| f.index);
        let refused = match request {
            Request::FindFeature(_) | Request::Status => Fault::Off,
            Request::Charging
            | Request::Connection
            | Request::Wake(_)
            | Request::Sidetone
            | Request::SetSidetone(_)
            | Request::PowerOff
            | Request::SetPowerOff(_)
            | Request::Save => Fault::Declined,
        };
        self.ask(request, feature, |report| {
            match hidpp::reply(index, function, report) {
                Reply::Answer(parameters) => Some(read(parameters)),
                Reply::Error(_) => Some(Err(refused.clone())),
                Reply::Other => None,
            }
        })
    }

    fn find(&mut self, id: u16) -> Result<Feature, Fault> {
        self.call(Request::FindFeature(id), None, 0, |p| {
            hidpp::feature(id, p).ok_or(Fault::Missing)
        })
    }

    fn features(&mut self, known: &mut Features) -> Result<(), Fault> {
        if known.adc.is_none() {
            known.adc = Some(self.find(FEATURE_ADC)?);
        }
        if known.sidetone.is_none() {
            known.sidetone = match self.find(FEATURE_SIDETONE) {
                Ok(found) => Some(found),
                Err(Fault::Missing) => None,
                Err(fault) => return Err(fault),
            };
        }
        Ok(())
    }

    /// The same question to a PRO X 2: to its dongle, or passed on to the headset.
    fn pass(
        &mut self,
        request: Request,
        feature: Option<Feature>,
        function: u8,
    ) -> Result<Vec<u8>, Fault> {
        let index = feature.map_or(0, |f| f.index);
        self.ask(request, feature, |report| {
            let reply = match request {
                Request::FindFeature(FEATURE_BRIDGE) => centurion::dongle(0, 0, report),
                Request::Connection => centurion::dongle(centurion::BRIDGE, 0, report),
                Request::FindFeature(_)
                | Request::Status
                | Request::Charging
                | Request::Sidetone
                | Request::SetSidetone(_)
                | Request::PowerOff
                | Request::SetPowerOff(_)
                | Request::Wake(_)
                | Request::Save => centurion::headset(index, function, report),
            };
            match reply {
                Reply::Answer(parameters) => Some(Ok(parameters.to_vec())),
                Reply::Error(_) => Some(Err(Fault::Declined)),
                Reply::Other => None,
            }
        })
    }

    /// A feature of the headset behind the bridge.
    fn find_behind(&mut self, id: u16) -> Result<Feature, Fault> {
        let place = self.pass(Request::FindFeature(id), None, 0)?;
        hidpp::feature(id, &place).ok_or(Fault::Missing)
    }

    /// The battery of a PRO X 2 or a later one, asked only while it is connected.
    fn pro_x_2(&mut self, known: &mut Features) -> Result<Battery, Fault> {
        let battery = if let Some(battery) = known.adc {
            self.is_connected()?;
            battery
        } else {
            let bridge = self.pass(Request::FindFeature(FEATURE_BRIDGE), None, 0)?;
            let bridge = hidpp::feature(FEATURE_BRIDGE, &bridge).ok_or(Fault::Missing)?;
            // Everything else is sent to that place.
            if bridge.index != centurion::BRIDGE {
                return Err(Fault::Missing);
            }
            self.is_connected()?;
            let battery = self.find_behind(FEATURE_BATTERY)?;
            if self.model.family == Family::CenturionLater {
                self.later_settings(known)?;
            } else {
                self.pro_x_2_settings(known)?;
            }
            known.adc = Some(battery);
            battery
        };
        let said = self.pass(Request::Status, Some(battery), 0)?;
        Ok(centurion::battery(&said))
    }

    /// Looks for the sidetone and the timer of a PRO X 2.
    fn pro_x_2_settings(&mut self, known: &mut Features) -> Result<(), Fault> {
        // Each has another layout from this version on.
        for (id, other) in [
            (FEATURE_VOICE, centurion::OTHER_SIDETONE),
            (FEATURE_TIMER, centurion::OTHER_TIMER),
        ] {
            let found = match self.find_behind(id) {
                Ok(found) => Some(found).filter(|f| f.version < other),
                Err(Fault::Missing) => None,
                Err(fault) => return Err(fault),
            };
            if id == FEATURE_VOICE {
                known.sidetone = found;
            } else {
                known.timer = found;
            }
        }
        Ok(())
    }

    /// [`Fault::Off`] when the dongle of a PRO X 2 says that no headset is connected.
    fn is_connected(&mut self) -> Result<(), Fault> {
        let said = self.pass(Request::Connection, None, 0)?;
        match centurion::connected(&said) {
            Some(true) => Ok(()),
            Some(false) => Err(Fault::Off),
            None => Err(Fault::Declined),
        }
    }

    /// The same of an older Logitech headset.
    fn hidpp_sidetone(&mut self, features: &Features) -> Result<u8, Fault> {
        let feature = features.sidetone.ok_or(Fault::Missing)?;
        let level = self.call(Request::Sidetone, Some(feature), 0, first)?;
        if level > self.model.sidetone_max {
            return Err(out_of_range("sidetone level", level));
        }
        Ok(level)
    }

    /// The current sidetone level, on a model where it can be asked for.
    fn sidetone(&mut self, features: &Features) -> Result<u8, Fault> {
        if self.model.family == Family::AudezeMaxwell {
            return self.maxwell_sidetone();
        }
        if self.model.family == Family::Inzone || self.model.family == Family::InzoneBuds {
            return self.inzone_sidetone();
        }
        if self.model.family == Family::Razer || self.model.family == Family::RazerListening {
            return self.razer_sidetone();
        }
        if self.model.family == Family::RazerFeature {
            return self.razer_x_sidetone();
        }
        if self.model.is_astro() {
            return self.astro_sidetone();
        }
        if self.model.family == Family::RazerRemote {
            return self.remote_sidetone();
        }
        if self.model.family == Family::HidPp {
            return self.hidpp_sidetone(features);
        }
        if self.model.family == Family::ArctisPro {
            return self.pro_setting(0);
        }
        if self.model.family == Family::CorsairNew {
            return self.visited_sidetone();
        }
        let (family, max) = (self.model.family, self.model.sidetone_max);
        if family == Family::CenturionLater {
            return self.later_sidetone(features);
        }
        if family == Family::Centurion {
            return self.pro_x_2_sidetone(features);
        }
        if family == Family::ArctisNine {
            self.is_known_nine()?;
            return self.ask(Request::Sidetone, None, |r| {
                arctis_nine::sidetone(r).map(Ok)
            });
        }
        self.ask(Request::Sidetone, None, |r| {
            let said = match family {
                Family::NovaPro => nova_pro::sidetone(r),
                Family::CloudTwo => cloud_two::sidetone(r),
                Family::CloudThreeS => cloud_three::sidetone(r),
                Family::CloudThree => cloud_three_wireless::sidetone(r),
                // The guard sends the question to none of the others.
                Family::NovaPercent
                | Family::NovaSteps
                | Family::NovaFive
                | Family::ArctisOne
                | Family::ArctisSeven
                | Family::ArctisPro
                | Family::ArctisNine
                | Family::HidPp
                | Family::Centurion
                | Family::CenturionLater
                | Family::NovaElite
                | Family::GameBuds
                | Family::CorsairVoid
                | Family::CorsairNew
                | Family::CloudAlpha
                | Family::AudezeMaxwell
                | Family::Inzone
                | Family::InzoneBuds
                | Family::Razer
                | Family::RazerListening
                | Family::RazerFeature
                | Family::AstroThree
                | Family::AstroFour
                | Family::AstroFive
                | Family::RazerRemote
                | Family::RazerTells => nova::sidetone(family, max, r),
            };
            said.map(|v| v.map_err(Fault::Invalid))
        })
    }

    /// That of a PRO X 2.
    fn pro_x_2_sidetone(&mut self, features: &Features) -> Result<u8, Fault> {
        let feature = features.sidetone.ok_or(Fault::Missing)?;
        let said = self.pass(Request::Sidetone, Some(feature), 0)?;
        let level = centurion::sidetone(&said).ok_or(Fault::Missing)?;
        if level > self.model.sidetone_max {
            return Err(out_of_range("sidetone level", level));
        }
        Ok(level)
    }

    /// A further setting.
    fn extra(&mut self, features: &mut Features, what: Extra) -> Result<u8, Fault> {
        self.said.hertz = None;
        if self.is_nova() {
            return self.nova_extra(what);
        }
        if self.model.family == Family::ArctisNine {
            return self.nine_extra(what);
        }
        if matches!(self.model.family, Family::HidPp | Family::Centurion) {
            return self.logitech_extra(features, what);
        }
        if self.model.family == Family::CenturionLater {
            return self.later_extra(features, what);
        }
        if self.model.family == Family::Inzone || self.model.family == Family::InzoneBuds {
            return self.inzone_extra(what);
        }
        if self.model.family == Family::Razer || self.model.family == Family::RazerListening {
            return self.razer_extra(what);
        }
        if self.model.family == Family::RazerFeature {
            return self.razer_x_extra(what);
        }
        if self.model.is_astro() {
            return self.astro_extra(what);
        }
        if self.model.family == Family::RazerRemote {
            return self.remote_extra(what);
        }
        if self.model.family == Family::AudezeMaxwell {
            return self.maxwell_extra(what);
        }
        if self.model.family == Family::CorsairNew {
            return self.visited_extra(what);
        }
        if self.model.family == Family::CloudAlpha && what == Extra::VoicePrompts {
            return self.alpha_prompts();
        }
        Err(Fault::Missing)
    }

    /// Whether the voice prompts of a Cloud Alpha are on.
    fn alpha_prompts(&mut self) -> Result<u8, Fault> {
        self.link.write(&voice_prompts(self.model, None)?)?;
        self.hear(REPLY_SLICES, |r| {
            cloud_alpha::voice_prompts(r).map(|v| v.map_err(Fault::Invalid))
        })
    }

    /// Switches them, and returns what the headset then says.
    fn change_alpha_prompts(&mut self, features: &mut Features, value: u8) -> Result<u8, Fault> {
        self.is_on(features)?;
        let frame = voice_prompts(self.model, Some(value == 1))?;
        self.sent = true;
        self.link.write(&frame)?;
        self.pause(1)?;
        self.alpha_prompts()
    }

    /// The current power-off timer, in minutes.
    fn power_off(&mut self, features: &Features) -> Result<u8, Fault> {
        match self.model.family {
            Family::AudezeMaxwell => self.maxwell_power_off(),
            Family::Inzone | Family::InzoneBuds => self.inzone_power_off(),
            Family::Razer | Family::RazerListening => self.razer_power_off(),
            Family::RazerFeature => self.razer_x_power_off(),
            Family::RazerRemote => self.remote_power_off(),
            // None of them has it here.
            Family::AstroThree | Family::AstroFour | Family::AstroFive | Family::RazerTells => {
                Err(Fault::Missing)
            }
            Family::HidPp => {
                let feature = features
                    .adc
                    .filter(|f| f.version >= hidpp::POWER_OFF_VERSION)
                    .ok_or(Fault::Missing)?;
                self.call(Request::PowerOff, Some(feature), 1, first)
            }
            Family::Centurion => {
                let feature = features.timer.ok_or(Fault::Missing)?;
                first(&self.pass(Request::PowerOff, Some(feature), 0)?)
            }
            Family::CenturionLater => self.later_power_off(features),
            Family::CloudTwo => {
                self.ask(Request::PowerOff, None, |r| cloud_two::power_off(r).map(Ok))
            }
            Family::CloudThreeS => self.ask(Request::PowerOff, None, |r| {
                cloud_three::power_off(r).map(|v| v.map_err(Fault::Invalid))
            }),
            Family::CloudThree => self.ask(Request::PowerOff, None, |r| {
                cloud_three_wireless::power_off(r).map(Ok)
            }),
            Family::CloudAlpha => self.ask(Request::PowerOff, None, |r| {
                cloud_alpha::power_off(r).map(Ok)
            }),
            Family::ArctisNine => {
                self.is_known_nine()?;
                self.ask(Request::PowerOff, None, |r| {
                    arctis_nine::power_off(r).map(Ok)
                })
            }
            // In tens of minutes.
            Family::ArctisPro => self.pro_setting(2).map(|tens| tens.saturating_mul(10)),
            Family::GameBuds | Family::NovaElite => self.nova_power_off(),
            Family::NovaPro => self.ask(Request::PowerOff, None, |r| {
                nova_pro::power_off(r).map(|v| v.map_err(Fault::Invalid))
            }),
            Family::CorsairNew => self.visited_power_off(),
            // The guard sends the question to none of the others.
            Family::NovaPercent
            | Family::NovaSteps
            | Family::NovaFive
            | Family::ArctisOne
            | Family::ArctisSeven
            | Family::CorsairVoid => {
                self.ask(Request::PowerOff, None, |r| nova::power_off(r).map(Ok))
            }
        }
    }

    /// The battery of an Arctis 7, when its headset is connected.
    fn arctis_seven(&mut self) -> Result<Battery, Fault> {
        let connected = self.ask(Request::Connection, None, |r| {
            arctis::seven_connected(r).map(Ok)
        })?;
        match connected {
            Some(true) => {
                // Two questions at once bring back an old answer (torvalds/linux c912c0c,
                // `hid-steelseries-arctis.c` L115-L119).
                self.pause(1)?;
                self.ask(Request::Status, None, |r| arctis::seven_battery(r).map(Ok))
                    .map(Ok)
            }
            Some(false) => Ok(Ok(BatteryReport::HeadsetOff)),
            // The level is right only for a headset that is connected.
            None => Ok(Ok(BatteryReport::NotReported)),
        }
    }

    /// The batteries of both earbuds, for the two kinds that have them.
    fn both_earbuds(&mut self) -> Result<Vec<Battery>, Fault> {
        if self.model.family == Family::GameBuds {
            self.said.heard.clear();
            return self.game_buds().map(Vec::from);
        }
        self.buds_battery().map(Vec::from)
    }

    /// The battery (`None` when `known`, what the system already has, is used), and the balance.
    fn status(
        &mut self,
        features: &mut Features,
        known: bool,
    ) -> Result<(Option<Battery>, Option<Balance>), Fault> {
        self.said.heard.clear();
        match self.model.family {
            family @ (Family::NovaPercent | Family::NovaSteps | Family::NovaFive) => self
                .ask(Request::Status, None, |r| nova::status(family, r).map(Ok))
                .map(|s| (Some(s.battery), s.balance)),
            Family::HidPp => {
                self.features(features)?;
                let curves = self.model.curves.filter(|_| !known);
                let Some(curves) = curves else {
                    return Ok((None, None));
                };
                self.call(Request::Status, features.adc, 0, |p| {
                    Ok((Some(hidpp::battery(p, &curves)), None))
                })
            }
            // Also finds the settings, whoever has the level.
            Family::Centurion | Family::CenturionLater => {
                self.pro_x_2(features).map(|b| (Some(b), None))
            }
            _ if known => Ok((None, None)),
            Family::ArctisOne => self
                .ask(Request::Status, None, |r| arctis::one_status(r).map(Ok))
                .map(|b| (Some(b), None)),
            Family::ArctisSeven => self.arctis_seven().map(|b| (Some(b), None)),
            Family::ArctisPro => self.arctis_pro().map(|b| (Some(b), None)),
            Family::AudezeMaxwell => self.maxwell_battery().map(|b| (Some(b), None)),
            // The three of the Buds are read by [`Talk::buds_battery`].
            Family::Inzone | Family::InzoneBuds => self.inzone_battery().map(|b| (Some(b), None)),
            Family::Razer | Family::RazerListening => self.razer_battery().map(|b| (Some(b), None)),
            Family::AstroThree | Family::AstroFour | Family::AstroFive => self.astro_status(),
            Family::RazerRemote => self.remote_battery().map(|b| (Some(b), None)),
            // It is never asked.
            Family::RazerTells => Ok((Some(Ok(BatteryReport::NotReported)), None)),
            Family::RazerFeature => self.razer_x_battery().map(|b| (Some(b), None)),
            Family::ArctisNine => {
                let connected =
                    self.ask(Request::Status, None, |r| arctis_nine::connected(r).map(Ok))?;
                Ok(match connected {
                    Some(false) => (Some(Ok(BatteryReport::HeadsetOff)), None),
                    Some(true) | None => (Some(Ok(BatteryReport::NotReported)), None),
                })
            }
            Family::NovaPro => self
                .ask(Request::Status, None, |r| nova_pro::battery(r).map(Ok))
                .map(|b| (Some(b), None)),
            Family::NovaElite => self
                .ask(Request::Status, None, |r| {
                    nova_pro::elite_battery(r).map(Ok)
                })
                .map(|b| (Some(b), None)),
            // Both are read by [`Talk::game_buds`]; this is whether one of them is there.
            Family::GameBuds => self.game_buds().map(|[left, right]| {
                let there = matches!(left, Ok(BatteryReport::Level { .. }) | Err(_));
                (Some(if there { left } else { right }), None)
            }),
            Family::CorsairVoid => self
                .ask(Request::Status, None, |r| corsair::status(r).map(Ok))
                .map(|b| (Some(b), None)),
            Family::CorsairNew => self.newer_corsair(),
            Family::CloudTwo => {
                let level = self.ask(Request::Status, None, |r| cloud_two::battery(r).map(Ok))?;
                let charging =
                    self.ask(Request::Charging, None, |r| cloud_two::charging(r).map(Ok));
                Ok((Some(with_charging(level, charging)?), None))
            }
            Family::CloudThreeS => self.connected_level(
                cloud_three::connected,
                cloud_three::battery,
                cloud_three::charging,
            ),
            Family::CloudThree => self.connected_level(
                cloud_three_wireless::connected,
                cloud_three_wireless::battery,
                cloud_three_wireless::charging,
            ),
            Family::CloudAlpha => self.alpha_status(),
        }
    }

    /// The battery of a Cloud Alpha Wireless.
    fn alpha_status(&mut self) -> Result<(Option<Battery>, Option<Balance>), Fault> {
        let (battery, balance) = self.connected_level(
            cloud_alpha::connected,
            |r| cloud_alpha::battery(r).map(Some),
            cloud_alpha::charging,
        )?;
        // `HeadsetControl` 580e62d gives no level while it charges.
        let battery = battery.map(|b| {
            b.map(|report| match report {
                BatteryReport::Level {
                    charging: Some(true),
                    ..
                } => BatteryReport::Level {
                    charge: ReportedCharge::NotKnownWhileCharging,
                    charging: Some(true),
                },
                BatteryReport::Level { .. }
                | BatteryReport::HeadsetOff
                | BatteryReport::NotReported => report,
            })
        });
        Ok((battery, balance))
    }

    /// [`Fault::Missing`] unless an Arctis 9 has the firmware whose commands are known: with another one the same bytes could do
    /// something else.
    fn is_known_nine(&mut self) -> Result<(), Fault> {
        let known = self.ask(Request::Connection, None, |r| {
            arctis_nine::is_known(r).map(Ok)
        })?;
        self.said.nine_known = known;
        known.then_some(()).ok_or(Fault::Missing)
    }

    /// The batteries of the two `GameBuds`. [`Fault::Off`] when both are in the case or away.
    fn game_buds(&mut self) -> Result<[Battery; 2], Fault> {
        let both = self.ask(Request::Status, None, |r| nova_pro::buds(r).map(Ok))?;
        if both[0] == Ok(BatteryReport::HeadsetOff) {
            return Err(Fault::Off);
        }
        Ok(both)
    }

    /// The battery of an Arctis Pro Wireless, asked only while its base station says that it is connected.
    fn arctis_pro(&mut self) -> Result<Battery, Fault> {
        let connected = self.ask(Request::Connection, None, |r| {
            arctis::pro_connected(r).map(Ok)
        })?;
        let battery = match connected {
            Some(true) => {
                // The base station drops a question that comes too early, and may then stop answering
                // (torvalds/linux c912c0c, `hid-steelseries-arctis.c` L148-L152: 0.1 s).
                self.pause(3)?;
                self.ask(Request::Status, None, |r| arctis::pro_battery(r).map(Ok))?
            }
            Some(false) => Ok(BatteryReport::HeadsetOff),
            // It repeats an old level for a headset that is not connected.
            None => Ok(BatteryReport::NotReported),
        };
        Ok(battery)
    }

    /// Whether the headset is connected, then its level and whether it is charging, on a dongle where these
    /// are three questions.
    /// A newer Corsair headset. One on interface 4 is asked the way that `HeadsetControl` wakes it, without its software mode; whether something answers
    /// the receiver's part does not matter.
    fn newer_corsair(&mut self) -> Result<(Option<Battery>, Option<Balance>), Fault> {
        if self.model.interface != Some(3) {
            for step in 0..2 {
                match self.ask(Request::Wake(step), None, |r| {
                    matches!(r, [1, 0, 2, ..]).then_some(Ok(()))
                }) {
                    Ok(()) | Err(Fault::NoReply) => {}
                    Err(fault) => return Err(fault),
                }
            }
            return self.connected_level(corsair::connected, corsair::battery, corsair::charging);
        }
        let level = self.ask(Request::Status, None, |r| {
            corsair::battery(r).map(|b| b.ok_or(Fault::Off))
        })?;
        let charging = self.ask(Request::Charging, None, |r| corsair::charging(r).map(Ok));
        Ok((Some(with_charging(level, charging)?), None))
    }

    fn connected_level(
        &mut self,
        connected: impl Fn(&[u8]) -> Option<Option<bool>>,
        battery: impl Fn(&[u8]) -> Option<Option<Result<ReportedCharge, Invalid>>>,
        charging: impl Fn(&[u8]) -> Option<Option<bool>>,
    ) -> Result<(Option<Battery>, Option<Balance>), Fault> {
        if self.ask(Request::Connection, None, |r| connected(r).map(Ok))? == Some(false) {
            return Err(Fault::Off);
        }
        let level = self.ask(Request::Status, None, |r| {
            battery(r).map(|b| b.ok_or(Fault::Off))
        })?;
        let charging = self.ask(Request::Charging, None, |r| charging(r).map(Ok));
        Ok((Some(with_charging(level, charging)?), None))
    }
}

type Battery = Result<BatteryReport, Invalid>;

/// A value that a setting cannot have.
fn out_of_range(what: &'static str, raw: u8) -> Fault {
    Fault::Invalid(Invalid {
        what,
        raw: u16::from(raw),
    })
}

/// Whether `what` is asked for only when the headset was switched on, and after a change: it would need a question of its own, and more
/// questions can be heard ([`nova_more`]).
pub(super) fn asked_once(model: &Model, what: Extra) -> bool {
    let screen = [Extra::ScreenBrightness, Extra::ScreenOff, Extra::HomeScreen].contains(&what);
    match model.family {
        Family::NovaPercent | Family::RazerFeature => what.band().is_some(),
        Family::NovaFive => matches!(what, Extra::BluetoothBand(_)),
        Family::NovaPro | Family::NovaElite => screen,
        Family::ArctisNine
        | Family::HidPp
        | Family::Centurion
        | Family::CenturionLater
        | Family::CloudAlpha => true,
        // One answer of the GameBuds has them all.
        Family::GameBuds
        | Family::NovaSteps
        | Family::ArctisOne
        | Family::ArctisSeven
        | Family::ArctisPro
        | Family::CorsairVoid
        | Family::CorsairNew
        | Family::CloudTwo
        | Family::CloudThreeS
        | Family::CloudThree
        | Family::AudezeMaxwell
        | Family::Inzone
        | Family::InzoneBuds
        | Family::Razer
        | Family::RazerListening
        | Family::RazerRemote
        | Family::RazerTells
        | Family::AstroThree
        | Family::AstroFour
        | Family::AstroFive => false,
    }
}

/// Whether there was an answer since the headset was switched on, also that it has none.
fn is_answered<T>(reading: &Reading<T>) -> bool {
    match reading {
        Reading::Value { freshness, .. } => !matches!(freshness, Freshness::Stale { .. }),
        Reading::Unsupported { .. } => true,
        Reading::Error(error) => !matches!(
            error,
            ReadError::NotReadYet | ReadError::NotConnected | ReadError::LinkDropped
        ),
    }
}

/// Why a further setting is missing.
fn missing(what: Extra) -> &'static str {
    if what.band().is_some() {
        "Device Center does not know the equalizer that this headset has"
    } else if matches!(what, Extra::LogoLight | Extra::SideLight) {
        "this headset does not say what this light shows"
    } else {
        NOT_THERE
    }
}

/// The first parameter of a HID++ answer.
fn first(parameters: &[u8]) -> Result<u8, Fault> {
    parameters.first().copied().ok_or(Fault::NoReply)
}

/// The request that makes a change.
fn request_of(setting: HeadsetSetting) -> Result<Request, Fault> {
    Ok(match setting {
        HeadsetSetting::Sidetone(level) => Request::SetSidetone(level),
        HeadsetSetting::PowerOff(minutes) => Request::SetPowerOff(minutes),
        // Only a Maxwell has presets here, and it was dealt with above.
        HeadsetSetting::Equalizer(_) | HeadsetSetting::Extra(..) => return Err(Fault::Missing),
    })
}

/// A level with the answer to the question whether it is charging. Without that answer the level still
/// stands; charging is then not known.
fn with_charging(
    level: Result<ReportedCharge, Invalid>,
    charging: Result<Option<bool>, Fault>,
) -> Result<Battery, Fault> {
    let charging = match charging {
        Ok(state) => state,
        Err(Fault::NoReply) => None,
        Err(fault) => return Err(fault),
    };
    Ok(level.map(|charge| BatteryReport::Level { charge, charging }))
}

impl Session<'_> {
    fn now(&self) -> Timestamp {
        self.clock.now()
    }

    fn open(&self) -> Result<Talk<'_>, Fault> {
        Ok(self.talk(self.bus.open(self.dongle)?))
    }

    fn talk(&self, link: Box<dyn HidLink>) -> Talk<'_> {
        Talk {
            link,
            model: self.dongle.model,
            stop: self.stop,
            sent: false,
            kept: false,
            // Not the same ones each time: an answer that came too late must not fit a later question.
            tid: u16::try_from(self.now().as_millis().rem_euclid(0x1_0000)).unwrap_or(0),
            noise: None,
            left_on: false,
            said: Said::default(),
        }
    }

    /// Reads everything the headset has.
    pub(super) fn read(&self, s: &mut HeadsetSnapshot, features: &mut Features) {
        let system = self.bus.system_battery(self.dongle);
        let link = s.peripheral.link;
        let read = self.open().and_then(|mut talk| {
            talk.in_its_mode(features, |talk, features| {
                self.read_open(talk, s, features, system)
            })
        });
        if let Err(fault) = read {
            self.give_up(s, &fault);
            // The system's level needs no access of ours.
            if let (Some(report), HeadsetState::NoAccess) = (system, &s.state) {
                let now = self.now();
                s.peripheral.link = match link {
                    LinkState::Connected { .. } => link,
                    LinkState::Connecting
                    | LinkState::Reconnecting { .. }
                    | LinkState::Lost { .. }
                    | LinkState::NotConnected { .. } => LinkState::Connected { since: now },
                };
                s.set_battery(battery_reading(Ok(report), now));
            }
        }
    }

    fn read_open(
        &self,
        talk: &mut Talk<'_>,
        s: &mut HeadsetSnapshot,
        features: &mut Features,
        system: Option<BatteryReport>,
    ) -> Result<(), Fault> {
        let family = self.dongle.model.family;
        let balance = if matches!(family, Family::InzoneBuds | Family::GameBuds) {
            let parts = talk.both_earbuds()?;
            let now = self.now();
            s.is_on(now);
            s.set_batteries(parts.into_iter().map(|part| battery_reading(part, now)));
            None
        } else {
            let (battery, balance) = talk.status(features, system.is_some())?;
            // The dongle's word that the headset is off wins over a level the system still has.
            if battery == Some(Ok(BatteryReport::HeadsetOff)) {
                return Err(Fault::Off);
            }
            let now = self.now();
            s.is_on(now);
            if let Some(report) = system.map(Ok).or(battery) {
                s.set_battery(battery_reading(report, now));
            }
            balance
        };
        let now = self.now();
        if self.dongle.model.balance {
            s.balance = balance.map_or(Reading::Error(ReadError::NotReported), |value| {
                Reading::Value {
                    value,
                    freshness: Freshness::Snapshot { read_at: now },
                }
            });
        }
        // Of a Nova 5 only the battery and the balance are asked for every minute: its settings once, and after a change.
        // So are those of a headset whose answers are asked for twice.
        let once = is_five(self.dongle.model) || visited(self.dongle.model).is_some();
        if self.dongle.model.sidetone == Offer::Change && !(once && is_answered(&s.sidetone)) {
            let answer = talk.sidetone(features);
            let says_on_change = self.dongle.model.family == Family::CloudThreeS;
            s.sidetone_said_on_change = says_on_change && answer == Err(Fault::NoReply);
            if s.sidetone_said_on_change {
                // Not every firmware may answer. One that does not says it when it changes, so nothing is known
                // of a time it was away either.
                update(&mut s.sidetone, |old| match old {
                    Reading::Error(_)
                    | Reading::Value {
                        freshness: Freshness::Stale { .. },
                        ..
                    } => Reading::Error(ReadError::NotReported),
                    Reading::Value { .. } | Reading::Unsupported { .. } => old,
                });
            } else {
                self.settle(&mut s.sidetone, answer, NOT_THERE)?;
            }
        }
        if self.dongle.model.power_off == Offer::Change && !(once && is_answered(&s.power_off)) {
            let answer = talk.power_off(features);
            self.settle(&mut s.power_off, answer, NO_TIMER)?;
        }
        if self.dongle.model.family == Family::AudezeMaxwell {
            let answer = talk.maxwell_preset();
            self.settle(&mut s.equalizer, answer, NOT_THERE)?;
        }
        if self.dongle.model.limiter {
            let answer = talk.maxwell_limiter();
            self.limiter(&mut s.volume_limiter, answer)?;
        }
        for extra in &mut s.extras {
            let once = once || asked_once(self.dongle.model, extra.offer.what);
            if once && is_answered(&extra.reading) {
                continue;
            }
            let answer = talk.extra(features, extra.offer.what);
            self.settle(&mut extra.reading, answer, missing(extra.offer.what))?;
            extra.hertz = talk.said.hertz.or(extra.hertz);
        }
        self.read_told(talk, s)
    }

    /// What it only tells.
    fn read_told(&self, talk: &mut Talk<'_>, s: &mut HeadsetSnapshot) -> Result<(), Fault> {
        for told in &mut s.told {
            let answer = talk.nova_told(told.what);
            let mut reading = Reading::Error(ReadError::NotReadYet);
            self.settle(&mut reading, answer, NOT_THERE)?;
            told.reading = match reading {
                Reading::Value { value, freshness } => Reading::Value {
                    value: *value.shown(),
                    freshness,
                },
                Reading::Unsupported { reason } => Reading::Unsupported { reason },
                Reading::Error(error) => Reading::Error(error),
            };
        }
        Ok(())
    }

    /// Puts the answer about one setting in its reading. An answer that concerns the whole headset is
    /// passed on.
    fn settle(
        &self,
        reading: &mut Reading<WriteState<u8>>,
        answer: Result<u8, Fault>,
        missing: &str,
    ) -> Result<(), Fault> {
        match answer {
            Ok(value) => observe(
                reading,
                value,
                Freshness::Snapshot {
                    read_at: self.now(),
                },
            ),
            Err(Fault::NoReply) => *reading = Reading::Error(ReadError::NoReply),
            Err(Fault::Declined) => *reading = Reading::Error(ReadError::NotReported),
            Err(Fault::Invalid(Invalid { what, raw })) => *reading = invalid(what, raw),
            Err(Fault::Missing) => *reading = unsupported(missing),
            // Only a change ends so.
            Err(Fault::ChangedMore { .. }) => {
                *reading = Reading::Error(ReadError::NotReadYet);
            }
            Err(fault @ (Fault::Off | Fault::Hid(_) | Fault::Refused)) => return Err(fault),
        }
        Ok(())
    }

    /// Has a headset keep what was changed in its equalizer. Without an answer: it has none for this. While the app closes, nothing is
    /// waited for.
    pub(super) fn keep(&self, s: &mut HeadsetSnapshot, features: &mut Features) {
        features.unsaved = false;
        let kept = self.open().and_then(|mut talk| {
            talk.send(Request::Save, None)?;
            s.may_lose = false;
            talk.pause(SAVE_SLICES)
        });
        if let Err(fault) = kept
            && fault != Fault::Refused
        {
            tracing::debug!(?fault, "a headset could not be told to keep its equalizer");
        }
    }

    /// As [`Self::settle`] for the volume limiter, which is only read.
    fn limiter(
        &self,
        reading: &mut Reading<bool>,
        answer: Result<bool, Fault>,
    ) -> Result<(), Fault> {
        *reading = match answer {
            Ok(value) => Reading::Value {
                value,
                freshness: Freshness::Snapshot {
                    read_at: self.now(),
                },
            },
            Err(Fault::NoReply) => Reading::Error(ReadError::NoReply),
            Err(Fault::Declined) => Reading::Error(ReadError::NotReported),
            Err(Fault::Invalid(Invalid { what, raw })) => invalid(what, raw),
            Err(Fault::Missing) => unsupported(NOT_THERE),
            // Only a change ends so.
            Err(Fault::ChangedMore { .. }) => Reading::Error(ReadError::NotReadYet),
            Err(fault @ (Fault::Off | Fault::Hid(_) | Fault::Refused)) => return Err(fault),
        };
        Ok(())
    }

    /// Whether this is an interface that the rule for Linux leaves closed: it is there while the headset is off.
    fn is_the_closed_one(&self) -> bool {
        cfg!(not(windows))
            && matches!(self.dongle.model.linux_rule, LinuxRule::Interface(n) if n != self.dongle.interface)
    }

    /// Shows an equalizer as it was read after a change that moved more of it. What was not read is unknown, and is asked for next time.
    fn show_again(&self, s: &mut HeadsetSnapshot, moved: &[(Extra, Option<u8>)]) {
        let read_at = self.now();
        for extra in &mut s.extras {
            let Some((_, value)) = moved.iter().find(|(what, _)| *what == extra.offer.what) else {
                continue;
            };
            extra.reading = Reading::Error(ReadError::NotReadYet);
            if let Some(value) = value {
                observe(&mut extra.reading, *value, Freshness::Snapshot { read_at });
            }
        }
    }

    /// The headset could not be read.
    fn give_up(&self, s: &mut HeadsetSnapshot, fault: &Fault) {
        let state = match fault {
            Fault::Off => HeadsetState::Off,
            Fault::NoReply | Fault::Declined | Fault::Invalid(_) | Fault::Missing => {
                HeadsetState::NoAnswer
            }
            Fault::Hid(HidError::PermissionDenied) if self.is_the_closed_one() => {
                HeadsetState::SeemsOff
            }
            Fault::Hid(HidError::PermissionDenied) => HeadsetState::NoAccess,
            Fault::Hid(HidError::Unplugged) => HeadsetState::Unplugged,
            Fault::Hid(
                e @ (HidError::NotTheListedInterface
                | HidError::Os(_)
                | HidError::NotOnThisPlatform),
            ) => HeadsetState::Failed(e.to_string()),
            // The service is stopping, or a change ended so: what is known stays as it is.
            Fault::Refused | Fault::ChangedMore { .. } => return,
        };
        let quiet = state == HeadsetState::NoAnswer;
        s.is_gone(state, self.now());
        if quiet {
            for battery in &mut s.peripheral.batteries {
                update(&mut battery.reading, |old| match old {
                    Reading::Error(_) => Reading::Error(ReadError::NoReply),
                    Reading::Value { .. } | Reading::Unsupported { .. } => old,
                });
            }
        }
    }

    /// Whether `setting` can be asked for on this model. `opened`: a person opened what a trial can open.
    pub(super) fn allowed(
        model: &Model,
        setting: HeadsetSetting,
        opened: bool,
    ) -> Result<(), ApiError> {
        let (offer, valid, what) = match setting {
            HeadsetSetting::Extra(what, value) => match model.extra(what) {
                Some(offer) => match only_shown(model, what)
                    .filter(|_| !(opened && super::trials::is_tried(what)))
                {
                    Some(why) => (Offer::No(why), false, what.title()),
                    None => (Offer::Change, offer.takes(value), what.title()),
                },
                None => (Offer::No(super::NO_EXTRA), false, what.title()),
            },
            HeadsetSetting::Equalizer(number) => {
                let presets = super::equalizer_presets(model);
                let offer = if presets.is_empty() {
                    Offer::No(super::NO_EQUALIZER)
                } else {
                    Offer::Change
                };
                (
                    offer,
                    (1..=presets.len()).contains(&usize::from(number)),
                    "equalizer preset",
                )
            }
            HeadsetSetting::Sidetone(level) => (
                model.sidetone,
                level <= model.sidetone_max,
                "sidetone level",
            ),
            HeadsetSetting::PowerOff(minutes) => (
                model.power_off,
                model.power_off_choices.contains(&minutes),
                "power-off time",
            ),
        };
        match offer {
            Offer::No(reason) => Err(ApiError::Refused { reason }),
            Offer::Change if !valid => Err(ApiError::InvalidValue { what }),
            Offer::Change => Ok(()),
        }
    }

    /// Sends `frame`, which nothing confirms, once, to a headset whose dongle does not say that it is off. The time after it is the one that a
    /// headset takes to keep its settings: it hears nothing meanwhile.
    pub(super) fn send(
        &self,
        s: &mut HeadsetSnapshot,
        features: &mut Features,
        frame: &Frame,
    ) -> Result<(), ApiError> {
        let mut sent = false;
        let end = self.open().and_then(|mut talk| {
            let (battery, _) = talk.status(features, false)?;
            if battery == Some(Ok(BatteryReport::HeadsetOff)) {
                return Err(Fault::Off);
            }
            talk.link.write(frame)?;
            sent = true;
            talk.pause(SAVE_SLICES)
        });
        match end {
            Ok(()) => Ok(()),
            // It went out. What came of it nobody knows in any case.
            Err(_) if sent => Ok(()),
            Err(Fault::Refused) => Err(ApiError::Shutdown),
            Err(fault) => {
                self.give_up(s, &fault);
                Err(if s.state == HeadsetState::NoAccess {
                    ApiError::Refused {
                        reason: s.no_access,
                    }
                } else {
                    ApiError::NotConnected
                })
            }
        }
    }

    /// Makes a change and waits until the headset has said what it is set to now.
    pub(super) fn change(
        &self,
        s: &mut HeadsetSnapshot,
        features: &mut Features,
        setting: HeadsetSetting,
    ) -> Result<WriteOutcome, ApiError> {
        let (mut sent, mut kept) = (false, false);
        let mut moved = Vec::new();
        let answer = self.open().and_then(|mut talk| {
            let answer = talk.in_its_mode(features, |talk, features| {
                let answer = talk.change(features, setting);
                if matches!(answer, Err(Fault::ChangedMore { .. })) {
                    moved = talk.whole_equalizer(features, setting);
                }
                answer
            });
            (sent, kept) = (talk.sent, talk.kept);
            answer
        });
        let requested = setting.value();
        if sent && answer != Ok(requested) {
            // Never told to keep what may not be what was asked for, nor an earlier band that waits for it.
            s.may_lose |= std::mem::take(&mut features.unsaved);
        } else if kept {
            s.may_lose = false;
        }
        if let Err(Fault::ChangedMore { put_back }) = answer {
            self.show_again(s, &moved);
            return Err(ApiError::ChangedMore { put_back });
        }
        let reading = setting
            .reading_of(s)
            .ok_or(ApiError::Refused { reason: NOT_THERE })?;
        match answer {
            Ok(value) => {
                let read_at = self.now();
                observe(reading, value, Freshness::Snapshot { read_at });
                Ok(if value == requested {
                    WriteOutcome::Confirmed
                } else {
                    WriteOutcome::NotConfirmed
                })
            }
            Err(fault) => {
                fail(reading, requested);
                match fault {
                    // It may or may not have taken the change.
                    Fault::NoReply | Fault::Invalid(_) => Ok(WriteOutcome::NotConfirmed),
                    Fault::Declined => Err(ApiError::Refused { reason: DECLINED }),
                    Fault::Missing => Err(ApiError::Refused {
                        reason: if matches!(setting, HeadsetSetting::Extra(Extra::Tap(_), _)) {
                            NO_WAY_BACK
                        } else {
                            NOT_THERE
                        },
                    }),
                    Fault::Refused => Err(ApiError::Shutdown),
                    // Dealt with above.
                    Fault::ChangedMore { put_back } => Err(ApiError::ChangedMore { put_back }),
                    Fault::Off | Fault::Hid(_) => {
                        self.give_up(s, &fault);
                        if sent {
                            return Ok(WriteOutcome::NotConfirmed);
                        }
                        Err(if s.state == HeadsetState::NoAccess {
                            ApiError::Refused {
                                reason: s.no_access,
                            }
                        } else {
                            ApiError::NotConnected
                        })
                    }
                }
            }
        }
    }
}

impl Talk<'_> {
    /// Every band beside that of `setting`, itself included, as the headset has it now. After one that is not known no other is asked for.
    fn whole_equalizer(
        &mut self,
        features: &mut Features,
        setting: HeadsetSetting,
    ) -> Vec<(Extra, Option<u8>)> {
        let HeadsetSetting::Extra(of, _) = setting else {
            return Vec::new();
        };
        let bands = self.model.extras.iter().map(|e| e.what);
        let mut known = true;
        let read = bands.filter(|b| equalizer::is_beside(of, *b)).map(|band| {
            let value = known.then(|| self.extra(features, band).ok()).flatten();
            known = value.is_some();
            (band, value)
        });
        read.collect()
    }

    /// [`Fault::Off`] unless the dongle says that the headset is on.
    fn is_on(&mut self, features: &mut Features) -> Result<(), Fault> {
        match self.status(features, false)?.0 {
            Some(Ok(BatteryReport::Level { .. }) | Err(_)) => Ok(()),
            Some(Ok(BatteryReport::HeadsetOff | BatteryReport::NotReported)) | None => {
                Err(Fault::Off)
            }
        }
    }

    /// The same for an Arctis 9, which has no level.
    fn is_connected_nine(&mut self) -> Result<(), Fault> {
        let connected = self.ask(Request::Status, None, |r| arctis_nine::connected(r).map(Ok))?;
        (connected == Some(true)).then_some(()).ok_or(Fault::Off)
    }

    /// Sends a change to a Cloud III Wireless and waits for the headset's own word.
    fn told_by_cloud_three(
        &mut self,
        request: Request,
        setting: HeadsetSetting,
    ) -> Result<u8, Fault> {
        // The dongle repeats a change at once. The headset's own word comes up to a second later.
        self.ask(request, None, |r| match setting {
            HeadsetSetting::Sidetone(_) => {
                cloud_three_wireless::sidetone_changed(r).map(|v| v.map_err(Fault::Invalid))
            }
            HeadsetSetting::PowerOff(_) => cloud_three_wireless::power_off_changed(r).map(Ok),
            HeadsetSetting::Equalizer(_) | HeadsetSetting::Extra(..) => None,
        })
    }

    /// Sends a change to a feature of HID++.
    fn change_hidpp(
        &mut self,
        features: &mut Features,
        setting: HeadsetSetting,
        request: Request,
    ) -> Result<(), Fault> {
        self.features(features)?;
        let (feature, function) = match setting {
            HeadsetSetting::Sidetone(_) => (features.sidetone, 1),
            HeadsetSetting::PowerOff(_) => (
                features
                    .adc
                    .filter(|f| f.version >= hidpp::POWER_OFF_VERSION),
                2,
            ),
            HeadsetSetting::Equalizer(_) | HeadsetSetting::Extra(..) => return Err(Fault::Missing),
        };
        let feature = feature.ok_or(Fault::Missing)?;
        self.call(request, Some(feature), function, first)?;
        Ok(())
    }

    /// Sends a change and returns the value the headset then says it has.
    fn change(&mut self, features: &mut Features, setting: HeadsetSetting) -> Result<u8, Fault> {
        match self.model.family {
            Family::AudezeMaxwell => self.maxwell_change(setting),
            Family::Inzone | Family::InzoneBuds => self.inzone_change(setting),
            Family::Razer | Family::RazerListening => self.razer_change(setting),
            Family::RazerFeature => self.razer_x_change(features, setting),
            Family::RazerRemote => self.remote_change(setting),
            Family::RazerTells => Err(Fault::Missing),
            Family::AstroThree | Family::AstroFour | Family::AstroFive => {
                self.astro_change(setting)
            }
            Family::NovaPercent
            | Family::NovaSteps
            | Family::NovaFive
            | Family::ArctisOne
            | Family::ArctisSeven
            | Family::ArctisPro
            | Family::ArctisNine
            | Family::NovaPro
            | Family::NovaElite
            | Family::GameBuds
            | Family::HidPp
            | Family::Centurion
            | Family::CenturionLater
            | Family::CorsairVoid
            | Family::CorsairNew
            | Family::CloudTwo
            | Family::CloudThreeS
            | Family::CloudThree
            | Family::CloudAlpha => match setting {
                HeadsetSetting::Extra(what, value) => self.change_extra(features, what, value),
                HeadsetSetting::Sidetone(_)
                | HeadsetSetting::PowerOff(_)
                | HeadsetSetting::Equalizer(_) => self.change_by_request(features, setting),
            },
        }
    }

    /// The same for a further setting of the Arctis and Logitech headsets.
    fn change_extra(
        &mut self,
        features: &mut Features,
        what: Extra,
        value: u8,
    ) -> Result<u8, Fault> {
        if self.is_nova() {
            self.nova_change(features, what, value)
        } else if self.model.family == Family::CloudAlpha && what == Extra::VoicePrompts {
            self.change_alpha_prompts(features, value)
        } else if self.model.family == Family::ArctisNine {
            self.nine_change(features, what, value)
        } else if self.model.family == Family::CenturionLater {
            self.later_change(features, what, value)
        } else {
            self.logitech_change(features, what, value)
        }
    }

    fn change_centurion(
        &mut self,
        features: &mut Features,
        setting: HeadsetSetting,
        request: Request,
    ) -> Result<(), Fault> {
        self.is_on(features)?;
        let feature = match setting {
            HeadsetSetting::Sidetone(_) => features.sidetone,
            HeadsetSetting::PowerOff(_) => features.timer,
            HeadsetSetting::Equalizer(_) | HeadsetSetting::Extra(..) => return Err(Fault::Missing),
        };
        self.pass(request, Some(feature.ok_or(Fault::Missing)?), 1)?;
        Ok(())
    }

    /// It needs a while between two reports.
    fn change_arctis_pro(
        &mut self,
        features: &mut Features,
        request: Request,
    ) -> Result<(), Fault> {
        self.is_on(features)?;
        self.pause(3)?;
        self.send(request, None)?;
        self.pause(3)?;
        self.is_on(features)
    }

    /// The same for the headsets that are asked in [`Request`]s.
    fn change_by_request(
        &mut self,
        features: &mut Features,
        setting: HeadsetSetting,
    ) -> Result<u8, Fault> {
        let request = request_of(setting)?;
        match self.model.family {
            Family::HidPp => self.change_hidpp(features, setting, request)?,
            Family::Centurion => self.change_centurion(features, setting, request)?,
            Family::CenturionLater => self.later_set(features, setting)?,
            Family::CloudThreeS => {
                self.is_on(features)?;
                if matches!(setting, HeadsetSetting::Sidetone(_)) {
                    // The headset sends a report of its own when this changes.
                    match self.ask(request, None, |r| cloud_three::sidetone_changed(r).map(Ok)) {
                        Err(Fault::NoReply) => {}
                        answer => return answer,
                    }
                } else {
                    self.send(request, None)?;
                    self.pause(1)?;
                }
            }
            Family::CloudThree => {
                self.is_on(features)?;
                let told = self.told_by_cloud_three(request, setting)?;
                if told != setting.value() {
                    return Ok(told);
                }
            }
            Family::NovaFive => {
                // As for the others below. How this one keeps a setting has one source, so it is not told to.
                self.is_on(features)?;
                self.send(request, None)?;
                self.pause(1)?;
                self.is_on(features)?;
            }
            Family::CloudAlpha => {
                self.is_on(features)?;
                self.send(request, None)?;
                self.pause(1)?;
            }
            Family::ArctisNine => {
                self.is_known_nine()?;
                self.is_connected_nine()?;
                self.send(request, None)?;
                self.pause(1)?;
                self.is_connected_nine()?;
            }
            Family::ArctisPro => self.change_arctis_pro(features, request)?,
            Family::NovaPro | Family::NovaElite | Family::GameBuds => {
                if let Some(other) = self.change_nova_pro(features, setting, request)? {
                    return Ok(other);
                }
            }
            Family::NovaPercent | Family::NovaSteps => {
                return self.change_and_keep(features, setting, request);
            }
            Family::CloudTwo
            | Family::CorsairVoid
            | Family::CorsairNew
            | Family::ArctisOne
            | Family::ArctisSeven
            // Dealt with above.
            | Family::AudezeMaxwell
            | Family::Inzone
            | Family::InzoneBuds
            | Family::Razer
            | Family::RazerListening
            | Family::RazerFeature
            | Family::AstroThree
            | Family::AstroFour
            | Family::AstroFive
            | Family::RazerRemote
            | Family::RazerTells => {
                self.send(request, None)?;
                self.pause(1)?;
            }
        }
        self.said(features, setting)
    }

    /// Changes a setting of a Nova 7, and tells it to keep it only after it said that it has it.
    fn change_and_keep(
        &mut self,
        features: &mut Features,
        setting: HeadsetSetting,
        request: Request,
    ) -> Result<u8, Fault> {
        // The dongle takes and repeats a setting for a headset that is off, which confirms nothing.
        self.is_on(features)?;
        self.send(request, None)?;
        self.pause(1)?;
        self.is_on(features)?;
        let says = self.said(features, setting)?;
        if says == setting.value() {
            self.send(Request::Save, None)?;
            self.pause(SAVE_SLICES)?;
        }
        Ok(says)
    }

    /// What the headset says of the setting that was changed.
    fn said(&mut self, features: &mut Features, setting: HeadsetSetting) -> Result<u8, Fault> {
        match setting {
            HeadsetSetting::Sidetone(_) => self.sidetone(features),
            HeadsetSetting::PowerOff(_) => self.power_off(features),
            HeadsetSetting::Equalizer(_) | HeadsetSetting::Extra(..) => Err(Fault::Missing),
        }
    }

    /// Sends a change to a Nova Pro Wireless or a later one, and tells it to keep it, once, only after it said that it has it. Else it
    /// is what it says it has.
    fn change_nova_pro(
        &mut self,
        features: &mut Features,
        setting: HeadsetSetting,
        request: Request,
    ) -> Result<Option<u8>, Fault> {
        self.is_on(features)?;
        self.send(request, None)?;
        self.pause(1)?;
        self.is_on(features)?;
        let says = self.said(features, setting)?;
        if says != setting.value() {
            return Ok(Some(says));
        }
        self.before_saving()?;
        self.send(Request::Save, None)?;
        self.pause(SAVE_SLICES)?;
        Ok(None)
    }
}
