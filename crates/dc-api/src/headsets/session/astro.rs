//! Astro A50, over its base. What the base says of a headset that is off is old: a generation 4 tells whether it is on, the
//! others cannot.

use dc_protocol::headsets::astro::{
    Reply, balance, battery, five_battery, linked, reply, setting, three,
};
use dc_protocol::headsets::guard::astro::{Ask, Slider, encode};
use dc_protocol::headsets::models::{Extra, Family};
use dc_protocol::headsets::{Balance, BatteryReport};

use super::{Battery, Fault, HeadsetSetting, REPLY_SLICES, Talk};

/// The base says the old preset for a while (`Sapd/HeadsetControl` 580e62d, `logitech_astro_a50_gen4.hpp` L410-L422).
const PRESET_SLICES: u32 = 2;
const PRESET_TRIES: u32 = 8;

impl Talk<'_> {
    fn astro(&mut self, ask: Ask) -> Result<Vec<u8>, Fault> {
        self.tid = self.tid.wrapping_add(1);
        // 1 to 3: other programs always send 0 (`tdryer/eh-fifty` 57066cc, `eh_fifty.py` L79-L111), and see our answers as
        // we see theirs.
        let counter = match self.tid.checked_rem(3) {
            Some(1) => 1,
            Some(2) => 2,
            Some(_) | None => 3,
        };
        let family = self.model.family;
        let frame = encode(self.model, ask, counter)?;
        self.sent |= ask.changes();
        self.link.write(&frame)?;
        self.hear(REPLY_SLICES, |report| {
            match reply(family, ask, counter, report) {
                Reply::Data(data) => Some(Ok(data.to_vec())),
                Reply::HeadsetOff => Some(Err(Fault::Off)),
                Reply::Refused => Some(Err(Fault::Declined)),
                Reply::Other => None,
            }
        })
    }

    /// The battery and the balance. The base of a generation 4 keeps the last level of a headset that is off, so it is asked
    /// first whether it is on.
    pub(super) fn astro_status(&mut self) -> Result<(Option<Battery>, Option<Balance>), Fault> {
        let said = Some(Ok(BatteryReport::NotReported));
        if self.model.family == Family::AstroThree {
            let (level, balance) = three(&self.astro(Ask::Balance)?);
            return Ok((level.or(said), balance));
        }
        let five = self.model.family == Family::AstroFive;
        if !five {
            self.astro_is_on()?;
        }
        let data = self.astro(Ask::Battery)?;
        let level = if five {
            five_battery(&data)
        } else {
            battery(&data)
        };
        let most = if five { 12 } else { u8::MAX };
        let dial = match self.astro(Ask::Balance) {
            Ok(data) => data.first().map(|v| balance(*v, most)),
            Err(
                Fault::NoReply
                | Fault::Declined
                | Fault::Invalid(_)
                | Fault::Missing
                | Fault::ChangedMore { .. },
            ) => None,
            Err(fault @ (Fault::Off | Fault::Hid(_) | Fault::Refused)) => return Err(fault),
        };
        Ok((level.or(said), dial))
    }

    /// [`Fault::Off`] when a generation 4 says that its headset is not on.
    fn astro_is_on(&mut self) -> Result<(), Fault> {
        match linked(&self.astro(Ask::Linked)?) {
            Some(true) => Ok(()),
            Some(false) => Err(Fault::Off),
            None => Err(Fault::NoReply),
        }
    }

    fn astro_value(&mut self, ask: Ask) -> Result<u8, Fault> {
        setting(ask, &self.astro(ask)?)
            .ok_or(Fault::NoReply)?
            .map_err(Fault::Invalid)
    }

    pub(super) fn astro_sidetone(&mut self) -> Result<u8, Fault> {
        self.astro_value(Ask::Slider(Slider::Sidetone))
    }

    pub(super) fn astro_extra(&mut self, what: Extra) -> Result<u8, Fault> {
        self.astro_value(question(HeadsetSetting::Extra(what, 0)).ok_or(Fault::Missing)?)
    }

    /// Reads the setting, changes it once, and reads it again. What the base does not say is not changed.
    pub(super) fn astro_change(&mut self, change: HeadsetSetting) -> Result<u8, Fault> {
        let asked = question(change).ok_or(Fault::Missing)?;
        if self.model.family == Family::AstroFour {
            self.astro_is_on()?;
        }
        self.astro_value(asked)?;
        let wanted = change.value();
        self.astro(match asked {
            Ask::Slider(slider) => Ask::SetSlider(slider, wanted),
            Ask::Gate => Ask::SetGate(wanted),
            Ask::Preset => Ask::SetPreset(wanted),
            Ask::Linked
            | Ask::Battery
            | Ask::Balance
            | Ask::SetSlider(..)
            | Ask::SetGate(_)
            | Ask::SetPreset(_) => return Err(Fault::Missing),
        })?;
        let mut now = self.astro_value(asked)?;
        for _ in 1..PRESET_TRIES {
            if now == wanted || asked != Ask::Preset {
                break;
            }
            self.pause(PRESET_SLICES)?;
            now = self.astro_value(asked)?;
        }
        Ok(now)
    }
}

/// What a setting is read with.
fn question(setting: HeadsetSetting) -> Option<Ask> {
    let slider = |s| Some(Ask::Slider(s));
    match setting {
        HeadsetSetting::Sidetone(_) => slider(Slider::Sidetone),
        HeadsetSetting::PowerOff(_) | HeadsetSetting::Equalizer(_) => None,
        HeadsetSetting::Extra(what, _) => match what {
            Extra::MicrophoneLevel => slider(Slider::Microphone),
            Extra::StreamMicrophone => slider(Slider::StreamMicrophone),
            Extra::StreamChat => slider(Slider::StreamChat),
            Extra::StreamGame => slider(Slider::StreamGame),
            Extra::StreamAux => slider(Slider::StreamAux),
            Extra::NoiseGate => Some(Ask::Gate),
            Extra::Preset => Some(Ask::Preset),
            Extra::NoiseFilter
            | Extra::NoiseControl
            | Extra::AmbientLevel
            | Extra::VoiceFocus
            | Extra::Balance
            | Extra::StartNoise
            | Extra::StartBluetooth
            | Extra::VoicePrompts
            | Extra::VoiceLanguage
            | Extra::BlockCalls
            | Extra::DongleLight
            | Extra::NoiseLevel
            | Extra::CallSound
            | Extra::FunctionKey
            | Extra::PowerSaving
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
            | Extra::MicrophoneBand(_) => None,
        },
    }
}
