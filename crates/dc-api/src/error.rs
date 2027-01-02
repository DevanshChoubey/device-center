//! Errors the device API returns to front ends (rule B3: say what failed and what to do).

use thiserror::Error;

/// Why a Galaxy equalizer change is refused, as a sentence fragment. Front ends show it, with a
/// capital letter where it starts a sentence, in place of the equalizer controls.
///
/// The equalizer id BudsLink uses (0x56) is Samsung's RF test command. The right one (0x86) is sent
/// only to the models it is shown to work on; on every other, the Buds Pro among them, equalizer
/// changes stay turned off until it is checked there (`docs/galaxy-id-audit.md`).
pub const GALAXY_EQ_OFF: &str =
    "equalizer changes are turned off in this version while a safety fix is checked";

/// What is said when the Bluetooth service of this computer does not run, in the app and by `dcx` alike.
pub const SERVICE_GONE: &str =
    "The Bluetooth service of this computer is not running. Devices show up again when it is.";

/// Why a request to the device API failed.
#[derive(Debug, Clone, PartialEq, Eq, Error, serde::Serialize, serde::Deserialize)]
pub enum ApiError {
    /// No known device matches the request.
    #[error("no paired device matches; check the name or id with `dcx list`")]
    DeviceUnknown,
    /// The device is not connected.
    #[error("the device is not connected; connect it and try again")]
    NotConnected,
    /// The model does not have this feature.
    #[error("{feature} is not available on {model}")]
    FeatureNotOnModel {
        /// The feature asked for.
        #[serde(deserialize_with = "dc_core::constants::text")]
        feature: dc_core::constants::Text,
        /// The model name.
        #[serde(deserialize_with = "dc_core::constants::text")]
        model: dc_core::constants::Text,
    },
    /// An earlier change is still waiting for the device to confirm it.
    #[error("a change is already waiting for the device to confirm it; wait for it to finish")]
    WritePending,
    /// The system needs more time after waking before any Corsair setting can change.
    #[error("Corsair settings are paused for 30 seconds after wake; wait and try again")]
    CorsairCoolingDown {
        /// How much longer the Corsair write guard requires.
        remaining: std::time::Duration,
    },
    /// The system's wake timing could not be determined.
    #[error("Corsair settings are paused because the system wake time is unavailable; try again")]
    CorsairWakeUnavailable,
    /// The requested value is outside what the device accepts.
    #[error("the {what} is not a value the device accepts")]
    InvalidValue {
        /// Which value.
        #[serde(deserialize_with = "dc_core::constants::text")]
        what: dc_core::constants::Text,
    },
    /// The device refused the change, or last said that it would.
    #[error("{reason}")]
    Refused {
        /// Why, as a sentence fragment ("the device is busy; try again").
        #[serde(deserialize_with = "dc_core::constants::text")]
        reason: dc_core::constants::Text,
    },
    /// A power-off timer reads a time that is not of its menu and that no time we sent explains, so it is not written over.
    #[error(
        "the power-off timer reads {minutes} minutes, which device-center could not put back; change it in Edifier's app"
    )]
    TimerNotOurs {
        /// What it reads.
        minutes: u16,
    },
    /// The device took the change and moved something else with it, so the change does not count.
    #[error(
        "the headset changed more than was asked. {}",
        if *put_back { "The old equalizer was put back" } else { "The old equalizer could not be put back" }
    )]
    ChangedMore {
        /// Whether the old values were sent again and read back.
        put_back: bool,
    },
    /// The link dropped after some of an equalizer curve's bands had gone out, and the earbuds cannot say which they took.
    #[error(
        "the link dropped while the curve was going out, so only part of it may have been taken; send it again"
    )]
    SentInPart,
    /// Another program holds the device's control channel.
    #[error("another app is using the device's control channel; close it and try again")]
    ControlChannelBusy,
    /// The computer's own Bluetooth service holds the device's control channel (BlueZ).
    #[error(
        "the computer's own Bluetooth service is using the device's control channel; turn off \
         BlueZ's experimental features and try again"
    )]
    HeldBySystem,
    /// The device refused the connection to its control channel; it is tried again.
    #[error("the device refused the connection")]
    ConnectionRefused,
    /// The Bluetooth link or stack failed.
    #[error("Bluetooth error: {0}")]
    Transport(String),
    /// The device has not reported the current value of this feature yet, so a change cannot be
    /// built on it.
    #[error("the device has not reported its current {feature} yet; refresh and try again")]
    StateUnknown {
        /// The feature, in lower case ("noise control", "equalizer").
        #[serde(deserialize_with = "dc_core::constants::text")]
        feature: dc_core::constants::Text,
    },
    /// The system could not connect the device. It does not say which reason it was.
    #[error(
        "could not connect; the device may be switched off, out of range or busy with another \
         device"
    )]
    ConnectFailed,
    /// The system did not report the device connected (or disconnected) in time, so the change
    /// does not count.
    #[error(
        "the system did not report the device {} in time; check it with `dcx list`",
        if *connected { "connected" } else { "disconnected" }
    )]
    LinkNotConfirmed {
        /// What was asked for.
        connected: bool,
    },
    /// The Bluetooth adapter is switched off, so nothing was connected or disconnected.
    #[error("Bluetooth is off; turn it on and try again")]
    BluetoothOff,
    /// This computer has no Bluetooth adapter, so nothing was connected or disconnected.
    #[error("no Bluetooth adapter was found on this computer")]
    NoBluetoothAdapter,
    /// The Bluetooth service of this computer does not run, so nothing was listed, connected or disconnected. The words are the
    /// app's and `dcx`'s.
    #[error("{SERVICE_GONE}")]
    BluetoothServiceGone,
    /// The system does not allow device-center to use Bluetooth (macOS privacy settings), so
    /// nothing was connected or disconnected. The user can allow it and try again.
    #[error("{}. {}", dc_transport::PERMISSION_DENIED, crate::REFUSAL_RETRY_HINT)]
    PermissionDenied,
    /// Too many requests are already waiting for the device.
    #[error("too many requests are waiting for the device; wait for them to finish")]
    TooManyRequests,
    /// device-center does not handle this device (its model is not recognised, or its protocol
    /// is not ported yet); `reason` says which.
    #[error("{reason}")]
    NotSupported {
        /// Why, as a sentence fragment ("this device's model is not recognised").
        #[serde(deserialize_with = "dc_core::constants::text")]
        reason: dc_core::constants::Text,
    },
    /// The device-id key file could not be read or created.
    #[error("cannot use the device-id key file: {0}")]
    IdKey(String),
    /// The device API could not start its background worker.
    #[error("device-center could not start its background worker: {0}")]
    Startup(String),
    /// The device API is shutting down.
    #[error("device-center is shutting down")]
    Shutdown,
}
