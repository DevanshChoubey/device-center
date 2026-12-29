//! Per-device sessions: one async task drives one open link and publishes the device snapshot.
//!
//! The caller creates the `watch` channel with an initial [`DeviceSnapshot`] that already holds
//! the device's `id`, `name`, `model` and `class` (and whatever readings it wants shown until the
//! first replies, normally the stale values of the previous link or
//! [`DeviceSnapshot::not_connected`]). The session only ever changes `link`, `battery`,
//! `listening`, `equalizer` and `firmware`.
//!
//! [`DeviceSnapshot`]: crate::DeviceSnapshot
//! [`DeviceSnapshot::not_connected`]: crate::DeviceSnapshot::not_connected

use tokio::sync::oneshot;

use crate::{ApiError, Setting, WriteOutcome};

pub(crate) mod airpods;
pub(crate) mod bose;
pub(crate) mod cambridge;
pub(crate) mod cambridge_connect;
pub(crate) mod earbuds;
pub(crate) mod edifier;
pub(crate) mod galaxy;
pub(crate) mod gfps;
pub(crate) mod huawei;
pub(crate) mod jabra;
pub(crate) mod jbl;
pub(crate) mod nothing;
pub(crate) mod oppo;
pub(crate) mod pixel;
pub(crate) mod reading;
pub(crate) mod sennheiser;
pub(crate) mod sony_v1;
pub(crate) mod soundcore;
pub(crate) mod vivo;
pub(crate) mod watchdog;
pub(crate) mod xiaomi;

/// Capacity of a session's command channel (bounded, rule D2).
pub(crate) const COMMAND_CAPACITY: usize = 8;

/// A request to a running session.
#[derive(Debug)]
pub(crate) enum SessionCommand {
    /// Change a setting; the answer comes once the device confirmed it or did not.
    Set(Setting, oneshot::Sender<Result<WriteOutcome, ApiError>>),
    /// Read the device state again.
    Refresh,
    /// Use the row of a trial for this model (`true`), or the one everybody has (`false`), and read the settings again. Only the
    /// sessions of models in `dc_protocol::buds_trial` have two rows; the others leave everything as it is.
    Allow(bool),
    /// Close the link and end the session.
    Close,
}
