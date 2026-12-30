//! Sony INZONE headsets: every question has a number, and the echo of a change is no proof.

use std::sync::atomic::Ordering;

use dc_protocol::headsets::BatteryReport;
use dc_protocol::headsets::guard::inzone::{Ask, MINUTES, Noise, SIDETONE_MAX, encode};
use dc_protocol::headsets::inzone::{
    Stream, answer, battery, buds_batteries, linked, noise, up_to,
};
use dc_protocol::headsets::models::{Extra, Family};

use super::{Battery, Fault, HeadsetSetting, OTHER_REPORTS, REPLY_SLICES, SLICE, Talk};

/// The pause after a change before it is read: a quarter of a second, or the old value comes back
/// (`slauzinho/inzone-settings` 3806a2a, `PROTOCOL.md` L164-L175).
const SETTLE_SLICES: u32 = 3;

impl Talk<'_> {
    /// Sends one question and waits for the values of its own answer. Other programs share the channel, so theirs come, too.
    fn sony(&mut self, ask: Ask) -> Result<Vec<u8>, Fault> {
        self.tid = self.tid.wrapping_add(1);
        let tid = self.tid;
        let frame = encode(self.model, ask, tid)?;
        self.sent |= ask.id().1;
        self.link.write(&frame)?;
        let mut stream = Stream::default();
        let (mut quiet, mut others) = (0u32, 0u32);
        while quiet < REPLY_SLICES && others < OTHER_REPORTS {
            if self.stop.load(Ordering::Relaxed) {
                return Err(Fault::Refused);
            }
            let Some(report) = self.link.read(SLICE)? else {
                quiet = quiet.saturating_add(1);
                continue;
            };
            others = others.saturating_add(1);
            stream.push(&report);
            while let Some(packet) = stream.take() {
                if let Some(values) = answer(ask, tid, &packet) {
                    return Ok(values.to_vec());
                }
            }
        }
        Err(Fault::NoReply)
    }

    /// [`Fault::Off`] unless the receiver has its headset.
    fn inzone_is_linked(&mut self) -> Result<(), Fault> {
        match linked(&self.sony(Ask::Link)?) {
            Some(true) => Ok(()),
            Some(false) => Err(Fault::Off),
            None => Err(Fault::NoReply),
        }
    }

    /// The battery, asked only while the headset is linked.
    pub(super) fn inzone_battery(&mut self) -> Result<Battery, Fault> {
        self.inzone_is_linked()?;
        Ok(battery(&self.sony(Ask::Battery)?))
    }

    /// The batteries of the Buds: left, right and case.
    pub(super) fn buds_battery(&mut self) -> Result<[Battery; 3], Fault> {
        self.inzone_is_linked()?;
        Ok(buds_batteries(&self.sony(Ask::Battery)?))
    }

    fn sony_value(&mut self, ask: Ask, what: &'static str, most: u8) -> Result<u8, Fault> {
        let values = self.sony(ask)?;
        up_to(what, most, &values).map_err(Fault::Invalid)
    }

    pub(super) fn inzone_sidetone(&mut self) -> Result<u8, Fault> {
        self.sony_value(Ask::Sidetone, "sidetone level", SIDETONE_MAX)
    }

    /// The timer in minutes. After "never" an H9 II still has the last time in its second byte.
    pub(super) fn inzone_power_off(&mut self) -> Result<u8, Fault> {
        let most = MINUTES.last().copied().unwrap_or(0);
        self.sony_value(Ask::Sleep, "power-off timer", most)
    }

    /// Noise control, read once for all that is in it.
    fn sony_noise(&mut self) -> Result<Noise, Fault> {
        if let Some(known) = self.noise {
            return Ok(known);
        }
        let read = noise(&self.sony(Ask::Noise)?).map_err(Fault::Invalid)?;
        self.noise = Some(read);
        Ok(read)
    }

    pub(super) fn inzone_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        match what {
            Extra::NoiseFilter
            | Extra::Preset
            | Extra::BlockCalls
            | Extra::DongleLight
            | Extra::NoiseLevel
            | Extra::CallSound
            | Extra::FunctionKey
            | Extra::PowerSaving
            | Extra::MicrophoneLevel
            | Extra::NoiseGate
            | Extra::StreamMicrophone
            | Extra::StreamChat
            | Extra::StreamGame
            | Extra::StreamAux
            | Extra::StreamMain
            | Extra::CancellingLevel
            | Extra::WearSensor
            | Extra::GameBudsLeftSingle
            | Extra::GameBudsLeftDouble
            | Extra::GameBudsRightSingle
            | Extra::GameBudsRightDouble
            | Extra::LineOut
            | Extra::EarSidetone
            | Extra::MuteLight
            | Extra::ScreenBrightness
            | Extra::ScreenOff
            | Extra::HomeScreen
            | Extra::Surround
            | Extra::LogoLight
            | Extra::SideLight
            | Extra::Band(_)
            | Extra::BluetoothBand(_)
            | Extra::MicrophoneBand(_) => Err(Fault::Missing),
            Extra::NoiseControl => self.sony_noise().map(|n| n.mode),
            Extra::AmbientLevel => self.sony_noise().map(|n| n.level),
            Extra::VoiceFocus => self.sony_noise().map(|n| u8::from(n.voices)),
            Extra::Balance => self.sony_value(Ask::Balance, "balance", 100),
            Extra::StartNoise => self.sony_value(Ask::StartNoise, "noise control", 3),
            Extra::StartBluetooth => self.sony_value(Ask::StartBluetooth, "Bluetooth", 2),
            Extra::VoicePrompts => self.sony_value(Ask::Prompts, "voice prompts", 1),
            Extra::VoiceLanguage => self.sony_value(Ask::Language, "language", 2),
        }
    }

    /// Writes once, lets the headset settle, and reads the value again.
    pub(super) fn inzone_change(&mut self, setting: HeadsetSetting) -> Result<u8, Fault> {
        self.inzone_is_there()?;
        let ask = match setting {
            HeadsetSetting::Sidetone(v) => Ask::SetSidetone(v),
            HeadsetSetting::PowerOff(v) => Ask::SetSleep(v),
            HeadsetSetting::Equalizer(_) => {
                return Err(Fault::Missing);
            }
            HeadsetSetting::Extra(what, v) => self.sony_ask(what, v)?,
        };
        self.sony(ask)?;
        self.noise = None;
        self.pause(SETTLE_SLICES)?;
        match setting {
            HeadsetSetting::Sidetone(_) => self.inzone_sidetone(),
            HeadsetSetting::PowerOff(_) => self.inzone_power_off(),
            HeadsetSetting::Equalizer(_) => Err(Fault::Missing),
            HeadsetSetting::Extra(what, _) => self.inzone_extra(what),
        }
    }

    /// The headset must answer before anything is written to it.
    fn inzone_is_there(&mut self) -> Result<(), Fault> {
        if self.model.family == Family::InzoneBuds {
            return self.buds_battery().map(|_| ());
        }
        match self.inzone_battery()? {
            Ok(BatteryReport::HeadsetOff) => Err(Fault::Off),
            Ok(BatteryReport::Level { .. } | BatteryReport::NotReported) | Err(_) => Ok(()),
        }
    }

    /// What changes one further setting. Noise control is one block: it is read, and only the one thing in it is changed.
    fn sony_ask(&mut self, what: Extra, v: u8) -> Result<Ask, Fault> {
        Ok(match what {
            Extra::NoiseFilter
            | Extra::Preset
            | Extra::BlockCalls
            | Extra::DongleLight
            | Extra::NoiseLevel
            | Extra::CallSound
            | Extra::FunctionKey
            | Extra::PowerSaving
            | Extra::MicrophoneLevel
            | Extra::NoiseGate
            | Extra::StreamMicrophone
            | Extra::StreamChat
            | Extra::StreamGame
            | Extra::StreamAux
            | Extra::StreamMain
            | Extra::CancellingLevel
            | Extra::WearSensor
            | Extra::GameBudsLeftSingle
            | Extra::GameBudsLeftDouble
            | Extra::GameBudsRightSingle
            | Extra::GameBudsRightDouble
            | Extra::LineOut
            | Extra::EarSidetone
            | Extra::MuteLight
            | Extra::ScreenBrightness
            | Extra::ScreenOff
            | Extra::HomeScreen
            | Extra::Surround
            | Extra::LogoLight
            | Extra::SideLight
            | Extra::Band(_)
            | Extra::BluetoothBand(_)
            | Extra::MicrophoneBand(_) => {
                return Err(Fault::Missing);
            }
            Extra::NoiseControl => Ask::SetNoise(Noise {
                mode: v,
                ..self.sony_noise()?
            }),
            Extra::AmbientLevel => Ask::SetNoise(Noise {
                level: v,
                ..self.sony_noise()?
            }),
            Extra::VoiceFocus => Ask::SetNoise(Noise {
                voices: v == 1,
                ..self.sony_noise()?
            }),
            Extra::Balance => Ask::SetBalance(v),
            Extra::StartNoise => Ask::SetStartNoise(v),
            Extra::StartBluetooth => Ask::SetStartBluetooth(v),
            Extra::VoicePrompts => Ask::SetPrompts(v == 1),
            Extra::VoiceLanguage => Ask::SetLanguage(v),
        })
    }
}
