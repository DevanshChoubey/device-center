//! The Edifier part of a device snapshot: the readings only these earbuds have, the settings a
//! front end can ask for, and how the snapshot is filled when no session reads them.
//!
//! The Bluetooth name names the model when it is one of `dc_protocol::edifier::catalog`; any other
//! device is listed as [`FAMILY_LABEL`]. Batteries (left, right, case, or the one of headphones) and
//! the firmware are in the generic [`DeviceSnapshot`] fields; every Sony field is `Unsupported`. This
//! module is the only place a front end imports Edifier types from.

use dc_core::{Part, PartReading, ReadError, Reading, Timestamp, WriteState};

use dc_protocol::edifier::catalog::{
    BatterySource, ControlLink, EdifierModel, FAMILY_NAME, UNKNOWN,
};
pub use dc_protocol::edifier::messages::{EqPreset, Ldac, NoiseMode, SoundMode};
use dc_protocol::edifier::models::{EDIFIER_UUID, MANUFACTURER, NOTIFY, WRITE};
pub use dc_protocol::edifier::touch::{Gesture, TouchAction};
use dc_transport::LinkProfile;

use crate::DeviceSnapshot;
use crate::session::reading::{time_out, update};

/// What an Edifier device is called while its model is not known.
pub const FAMILY_LABEL: &str = FAMILY_NAME;

/// The noise control modes a front end may ask for on a device whose model is not known, in the order
/// to show them. For any device, [`EdifierReadings::noise_modes`] has them.
pub const SETTABLE_MODES: [NoiseMode; 3] = [
    NoiseMode::NoiseCancelling,
    NoiseMode::Ambient,
    NoiseMode::Off,
];

/// The readings only Edifier earbuds have.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct EdifierReadings {
    /// The noise control mode. A group other than the model's (the X5 Pro's, when the model is not
    /// known) is `Unsupported`.
    pub noise_control: Reading<WriteState<NoiseMode>>,
    /// The sound mode (game mode), on the models known to have it.
    pub sound_mode: Reading<WriteState<SoundMode>>,
    /// The equalizer preset, on the models known to have it.
    pub equalizer: Reading<WriteState<EqPreset>>,
    /// How LDAC is set, on the model known to say it. It cannot be changed here.
    pub ldac: Reading<Ldac>,
    /// The noise control modes that can be asked for, in the order to show them.
    pub noise_modes: Vec<NoiseMode>,
    /// The sound modes that can be asked for; empty when it is only read.
    pub sound_modes: Vec<SoundMode>,
    /// The equalizer presets that can be asked for; empty when it is only read.
    pub eq_presets: Vec<EqPreset>,
    /// What each tap or hold does, on a listed model that named the group of its gestures; empty until then.
    pub touch: Vec<TouchReading>,
    /// The minutes after which the earbuds turn themselves off, 0 for never: on a listed model that named a menu of them.
    pub power_off: Reading<WriteState<u16>>,
    /// The minutes that can be asked for, off first; empty until the earbuds name their menu.
    pub power_off_choices: Vec<u16>,
    /// What the timer said before this app first changed it, while that is something else than it says.
    pub power_off_before: Option<u16>,
}

/// What one tap or hold does.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TouchReading {
    /// Which tap or hold.
    pub gesture: Gesture,
    /// What it does.
    pub reading: Reading<WriteState<TouchAction>>,
    /// What it can be told to do.
    pub choices: Vec<TouchAction>,
    /// What it did before this app first changed it, while that is something else than it shows.
    pub before: Option<TouchAction>,
}

/// A setting a front end can ask Edifier earbuds to change.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum EdifierSetting {
    /// Change the noise control mode.
    NoiseControl(NoiseMode),
    /// Change the sound mode (game mode).
    SoundMode(SoundMode),
    /// Change the equalizer preset.
    Equalizer(EqPreset),
    /// Change what a tap or hold does.
    Touch(Gesture, TouchAction),
    /// Put back what a tap or hold did before this app first changed it.
    PutBackTouch(Gesture),
    /// Change after how many minutes the earbuds turn themselves off; 0 for never.
    PowerOffTimer(u16),
    /// Put back what the timer said before this app first changed it.
    PutBackPowerOffTimer,
}

/// The battery parts of earbuds.
pub(crate) const PARTS: [Part; 3] = [Part::Left, Part::Right, Part::Case];
/// The battery part of headphones.
pub(crate) const SINGLE: [Part; 1] = [Part::Single];

/// Why a feature the model is not known to have, or that cannot be read on it, has no value.
const NOT_READ: &str = "device-center does not read it on this model";

/// The battery parts of a model.
pub(crate) fn parts_of(model: &EdifierModel) -> &'static [Part] {
    match model.protocol.battery {
        BatterySource::DeviceState => &PARTS,
        BatterySource::Percent => &SINGLE,
    }
}

impl EdifierReadings {
    /// The readings of a model when each it has is `why`.
    pub(crate) fn unread(model: &EdifierModel, why: &ReadError) -> Self {
        fn has<T>(has: bool, why: &ReadError) -> Reading<T> {
            if has {
                Reading::Error(why.clone())
            } else {
                Reading::Unsupported {
                    reason: NOT_READ.to_owned(),
                }
            }
        }
        let p = model.protocol;
        Self {
            noise_control: has(p.noise.is_some() || p.asks_group, why),
            sound_mode: has(p.sound_modes.is_some(), why),
            equalizer: has(p.equalizer.is_some(), why),
            ldac: has(p.ldac, why),
            noise_modes: p.noise.map_or(&[][..], |n| n.modes.settable).to_vec(),
            sound_modes: p.sound_modes.map_or(&[][..], |c| c.settable).to_vec(),
            eq_presets: p.equalizer.map_or(&[][..], |c| c.settable).to_vec(),
            touch: Vec::new(),
            power_off: has(p.asks_group, why),
            power_off_choices: Vec::new(),
            power_off_before: None,
        }
    }

    /// Every value turns stale as of `since`. With `end_writes` a pending write is not confirmed.
    pub(crate) fn make_stale(&mut self, since: Timestamp, end_writes: bool) {
        fn stale<T>(
            old: Reading<WriteState<T>>,
            since: Timestamp,
            end: bool,
        ) -> Reading<WriteState<T>> {
            if end { time_out(old) } else { old }.make_stale(since)
        }
        update(&mut self.noise_control, |old| stale(old, since, end_writes));
        update(&mut self.sound_mode, |old| stale(old, since, end_writes));
        update(&mut self.equalizer, |old| stale(old, since, end_writes));
        update(&mut self.ldac, |old| old.make_stale(since));
        update(&mut self.power_off, |old| stale(old, since, end_writes));
        for one in &mut self.touch {
            update(&mut one.reading, |old| stale(old, since, end_writes));
        }
    }
}

/// The link to a model's control channel.
pub(crate) fn edifier_profile(model: &EdifierModel) -> LinkProfile {
    match model.protocol.link {
        ControlLink::LowEnergy => LinkProfile::Gatt {
            claim: dc_protocol::address::AddressClaim::Starts(MANUFACTURER),
            service: None,
            notify: NOTIFY,
            write: WRITE,
            asides: &[],
            discover: true,
        },
        ControlLink::Serial => LinkProfile::Rfcomm {
            service: EDIFIER_UUID,
        },
    }
}

/// [`edifier_model_unreadable`] for a device whose model is not known.
pub(crate) fn edifier_unreadable(s: &mut DeviceSnapshot, why: &ReadError) {
    edifier_model_unreadable(s, &UNKNOWN, why);
}

/// Fills the snapshot of a device that no session is reading: what the model reports is `why`.
pub(crate) fn edifier_model_unreadable(
    s: &mut DeviceSnapshot,
    model: &EdifierModel,
    why: &ReadError,
) {
    fill_sony_fields(s);
    s.firmware = if model.protocol.version {
        Reading::Error(why.clone())
    } else {
        Reading::Unsupported {
            reason: NOT_READ.to_owned(),
        }
    };
    s.parts = parts_of(model);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: Reading::Error(why.clone()),
        })
        .collect();
    s.edifier = Some(EdifierReadings::unread(model, why));
}

/// Every reading is `Unsupported` for `reason`: the device offers no control channel.
pub(crate) fn edifier_unsupported(s: &mut DeviceSnapshot, model: &EdifierModel, reason: &str) {
    fn no<T>(reason: &str) -> Reading<T> {
        Reading::Unsupported {
            reason: reason.to_owned(),
        }
    }
    fill_sony_fields(s);
    s.firmware = no(reason);
    s.parts = parts_of(model);
    s.battery = s
        .parts
        .iter()
        .map(|part| PartReading {
            part: *part,
            reading: no(reason),
        })
        .collect();
    s.edifier = Some(EdifierReadings {
        noise_control: no(reason),
        sound_mode: no(reason),
        equalizer: no(reason),
        ldac: no(reason),
        ..EdifierReadings::unread(model, &ReadError::NotConnected)
    });
}

/// Every Sony-only field is `Unsupported`.
fn fill_sony_fields(s: &mut DeviceSnapshot) {
    fn no<T>() -> Reading<T> {
        Reading::Unsupported {
            reason: "not available on Edifier devices".to_owned(),
        }
    }
    s.listening = no();
    s.equalizer = no();
    s.speak_to_chat = no();
    s.speak_to_chat_config = no();
    s.touch_functions = no();
    s.nc_cycle = no();
    s.dsee = no();
    s.pause_when_taken_off = no();
    s.auto_power_off = no();
    s.voice_notifications = no();
    s.paired_hosts = no();
}
