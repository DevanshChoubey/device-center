//! The Galaxy About page's view model (mock :1091, commit ad7aa27): Model and Firmware, and the
//! footnote. A state that replaces the settings shows the device page's About group instead
//! (`screens::galaxy_sub::gs_about`).

use dc_api::DeviceSnapshot;
use dc_core::{ReadError, Reading};

use crate::view::device::model_label;

/// The footnote under the group (mock :1091).
pub const FOOTNOTE: &str = "Firmware updates are done in the maker's app for now.";

/// The line under "—" when the earbuds have not pushed their firmware yet (mock :1091).
pub const NOT_REPORTED_YET: &str =
    "Not reported yet. The earbuds send it a moment after connecting.";

/// The firmware row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Firmware {
    /// The version the earbuds reported.
    Version(String),
    /// "—" and why there is no version.
    Missing(String),
}

/// The About page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct About {
    /// The model, as the Model row shows it.
    pub model: String,
    /// The firmware row.
    pub firmware: Firmware,
}

/// What the About page draws for `device`.
pub fn about(device: &DeviceSnapshot) -> About {
    let firmware = match &device.firmware {
        Reading::Value { value, .. } => Firmware::Version(value.clone()),
        Reading::Unsupported { reason } if reason == "not reported by this firmware" => {
            Firmware::Missing("Not reported by this firmware".to_owned())
        }
        Reading::Unsupported { reason } => Firmware::Missing(reason.clone()),
        // The session says `NotReported` for a firmware the earbuds have not pushed, which is the
        // mock's `nofw` state (mock :1091).
        Reading::Error(ReadError::NotReadYet | ReadError::NotReported) => {
            Firmware::Missing(NOT_REPORTED_YET.to_owned())
        }
        Reading::Error(ReadError::NoReply) => {
            Firmware::Missing("The earbuds did not answer".to_owned())
        }
        Reading::Error(
            e @ (ReadError::NotConnected
            | ReadError::ModelNotRecognised
            | ReadError::FeatureNotOnModel
            | ReadError::LinkDropped
            | ReadError::ControlChannelBusy
            | ReadError::InvalidValue { .. }),
        ) => Firmware::Missing(e.to_string()),
    };
    About {
        model: model_label(device),
        firmware,
    }
}
