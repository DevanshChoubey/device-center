//! Errors the device API returns to front ends (rule B3: say what failed and what to do).

use thiserror::Error;

/// Why a request to the device API failed.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ApiError {
    /// No known device matches the request.
    #[error("no paired device matches; check the name or id with `dc list`")]
    DeviceUnknown,
    /// The device is not connected.
    #[error("the device is not connected; connect it and try again")]
    NotConnected,
    /// The model does not have this feature.
    #[error("{feature} is not available on {model}")]
    FeatureNotOnModel {
        /// The feature asked for.
        feature: &'static str,
        /// The model name.
        model: &'static str,
    },
    /// An earlier change is still waiting for the device to confirm it.
    #[error("a change is already waiting for the device to confirm it; wait for it to finish")]
    WritePending,
    /// The requested value is outside what the device accepts.
    #[error("the {what} is not a value the device accepts")]
    InvalidValue {
        /// Which value.
        what: &'static str,
    },
    /// Another program holds the device's control channel.
    #[error("another app is using the device's control channel; close it and try again")]
    ControlChannelBusy,
    /// The Bluetooth link or stack failed.
    #[error("Bluetooth error: {0}")]
    Transport(String),
    /// The device API is shutting down.
    #[error("device-center is shutting down")]
    Shutdown,
}
