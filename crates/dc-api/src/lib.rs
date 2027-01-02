//! The device-center device API.
//!
//! Front ends (the CLI, later the app) import only this crate and `dc-core` (rule C1). They start
//! a [`DeviceManager`], read devices as [`DeviceSnapshot`]s, change them with [`Setting`]s and get
//! answers as [`Ticket`]s; every protocol type they need is re-exported here so they never import
//! `dc-protocol` or `dc-transport`.
//!
//! One session task drives each connected device and publishes its snapshot; a write counts as
//! applied only when the device confirms it (rule A5).

#[cfg(feature = "desktop")]
pub mod actions;
mod address;
pub mod airpods;
pub mod alerts;
mod apple_link;
mod bose_offer;
mod bose_own;
mod bose_snapshot;
pub mod buds_trials;
pub mod button_actions;

/// Bose types: its readings, settings and the value types they carry.
pub mod bose {
    pub use crate::bose_offer::{
        BoseFeature, BoseSupport, bose_asks_first, bose_auto_power_off_minutes, bose_change_off,
        bose_eq_read_at, bose_highest_noise_cancelling_level, bose_languages, bose_named_modes,
        bose_offered_modes, bose_prompt_switch_off, bose_reports_in_ear, bose_support,
    };
    pub use crate::bose_own::{
        bose_action, bose_button, bose_own_key, bose_own_shown, bose_own_title, bose_press,
        bose_shortcut_changes,
    };
    pub use crate::bose_snapshot::{
        AnrMode, AudioMode, BoseEqPreset, BoseReadings, BoseSetting, BoseShortcut, Cnc, EqBand,
        Language, Own, Sidetone, SpatialMode, VoicePrompts, bose_eq_preset_gains,
        bose_highest_mode,
    };
    /// Why a setting is only shown on a model: no real device was shown taking the change there. The
    /// reason of [`BoseSupport::ReadOnly`] for it, so a page where most settings have it can say it
    /// once.
    pub use dc_protocol::bose::guard::NOT_CONFIRMED;
}

pub mod cambridge;
pub mod check;
mod confirm;
mod console;
pub mod control;

/// The desktop around the app: tray icon, notifications, open at login, the media players and
/// the headset microphone and codec (`dc-desktop`), for front ends, which import only this crate (rule C1).
#[cfg(feature = "desktop")]
pub mod desktop {
    pub use dc_desktop::ambient;
    #[cfg(feature = "desktop-fake")]
    pub use dc_desktop::fake;
    pub use dc_desktop::session;
    pub use dc_desktop::{
        DesktopError, caps, codec, front, games, login, mic, notify, output, player, polled,
        programs, running, sandbox, screen, service, shortcuts, soundfix, tray,
    };

    pub mod press;

    /// The ids the microphone and codec backends name headsets by: the same ids the device manager gives
    /// them under `key` (see [`load_or_create_id_key`](crate::load_or_create_id_key)). The
    /// backend turns each address it reads into an id at once; no address reaches the app
    /// (rule D7).
    #[must_use]
    pub fn mic_ids(key: [u8; 32]) -> mic::DeviceIds {
        mic::DeviceIds::new(move |address| {
            crate::device_id::device_id(&key, dc_transport::BtAddr(address))
        })
    }
}
pub mod connected_inputs;
mod corsair_wake;
mod device_id;
mod disk;
pub mod earbuds;
pub mod edifier;
mod error;
mod events;
mod find_sound;
pub mod frames;
mod galaxy_gate;
mod galaxy_snapshot;
mod gfps_gate;
mod gfps_snapshot;
mod headphones;
pub mod headsets;
mod hosts;
pub mod huawei;
pub mod input_devices;
pub mod jabra;
pub mod jbl;
pub mod json;
pub mod live_lights;
mod manager;
pub mod noise;
mod not_tried;
pub mod nothing;
pub mod one_colour;
pub mod oppo;
mod pairing;
pub mod passive;
pub mod pause;
pub mod peripherals;
pub mod pixel;
mod pixel_snapshot;
mod refused;
mod saved_curves;
mod scan;
pub mod scenes;
pub mod sennheiser;
mod session;
mod snapshot;
pub mod sony;
pub mod sound_preset;
pub mod soundcore;
#[cfg(feature = "testing")]
pub mod testing;
mod ticket;
mod touch;
pub mod ui_guard;

/// Finding, verifying and installing new versions (`dc-update`), for front ends (rule C1).
pub mod update {
    pub use dc_update::*;
}
pub mod vivo;
pub mod works;
pub mod xiaomi;

use std::time::Duration;

/// What is said beside a power-off timer whose sources do not say when its time runs (Edifier, CMF Headphone Pro).
pub const POWER_OFF_WHILE_PLAYING: &str = "We do not know if it also turns off while music plays.";

/// How long a session waits for the reply to a request (upstream `waitForResponse`'s 5 s). A
/// front end uses it as the deadline of "the first read is in flight": past it, a reading still
/// not read is awaited only while [`DeviceSnapshot::awaiting_first_read`] says so.
pub const REPLY_WAIT: Duration = Duration::from_secs(5);

/// The `tracing` targets of device-center's own crates that `dcx --log` may show. No third-party
/// crate belongs here: bluer and zbus log object paths that hold addresses (D7). The front ends
/// import only `dc-api` (rule C1), so the list lives here.
pub const LOG_TARGETS: &[&str] = &[
    "dc_api",
    "dc_transport",
    "dc_transport_windows",
    "dc_transport_macos",
    "dc_protocol",
    "dc_cli",
];

pub use address::BluetoothAddress;
pub use confirm::{Confirmation, FIND_EFFECT, FORGET_EFFECT, PAIR_EFFECT, PairConfirmation};
pub use console::attach_parent_console;
/// The reason of [`ApiError::NotSupported`] when Windows refuses to connect or disconnect a device
/// that is not an audio device; front ends compare against it to show their own copy.
pub use dc_transport::run_with_main_loop;
pub use dc_transport::winrt::AUDIO_ONLY;
pub use device_id::{ID_KEY_FILE, load_or_create_id_key};
pub use error::{ApiError, GALAXY_EQ_OFF, SERVICE_GONE};
pub use events::DeviceEvent;
pub use find_sound::{FindAnswers, FindSound};
pub use galaxy_gate::{
    GalaxyFeature, GalaxyRefusal, galaxy_ambient_tone, galaxy_asks_first, galaxy_can_set,
    galaxy_can_set_feature, galaxy_noise_modes, galaxy_pinches, galaxy_reports_charging,
};
pub use galaxy_snapshot::{
    FindWear, GALAXY_CURVE_BANDS, GALAXY_CURVE_HZ, GALAXY_CURVE_LIMIT, GALAXY_FIND_WEAR_NOT_KNOWN,
    GALAXY_FIND_WORN, GalaxyCurve, GalaxyMore, GalaxySwitch, galaxy_switch_key,
};
pub use gfps_gate::gfps_can_set;
pub use headphones::{is_audio, last_headphones};
pub use hosts::lists_paired_hosts;
pub use manager::{
    DEFAULT_BACKOFF_MS, DeviceManager, EVENTS_CLOSED_HINT, LinkChange, ManagerConfig,
    REFUSAL_RETRY_HINT, SYSTEM_START_TIMEOUT,
};
pub use pairing::{
    Answer, CancelReason, CodeKind, LISTED_WITHIN, PAIR_TIMEOUT, PairDone, PairFailure, PairView,
    Pairing, Prompt, Recognition,
};
pub use scan::{AdapterView, Hint, NearbyRow, Scan, ScanView, Support, likely_model_by_name};
pub use snapshot::{
    AmbientCustom, AncState, AutoPowerOff, ConversationTimeout, CycleSet, DeviceSnapshot, EqPreset,
    Equalizer, GalaxyEq, GalaxyReadings, GalaxySetting, GfpsReadings, GfpsSetting, Listed,
    ListedBy, ListeningMode, NcAsmSetting, NcCycle, NoiseControl, NoiseCycle, PairedHost,
    PowerOffTime, Setting, SettingsSupport, Silence, Speak2ChatSensitivity, Speak2ChatTimeout,
    SpeakToChatConfig, TenBandEqualizer, TenBandPreset, TouchAction, TouchChoices, TouchFunction,
    TouchFunctions, TouchHold, WearState, WriteOutcome,
};
pub use ticket::{Repaint, Ticket};
pub use touch::{
    DeviceTouchControls, TouchControls, not_reported_by_device, touch_controls, touch_controls_of,
};
