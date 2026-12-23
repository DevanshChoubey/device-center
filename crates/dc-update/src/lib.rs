//! Finds new versions of device-center, verifies them and installs them.
//!
//! This is the only crate that uses the network, and only with its `network` feature: an HTTPS
//! GET of the latest release of this repository from GitHub, and of that release's files.
//! Nothing about the user, the computer or a device is sent.

mod channel;
mod engine;
mod http;
mod install;
mod release;
mod service;
mod store;
mod system;
mod verify;
mod version;

pub use channel::{Channel, DEB_MARKER, DEB_MARKER_TEXT, Facts, Os, channel, facts};
pub use engine::{Changed, Config, Engine, Phase, Problem, Restart, Status};
#[cfg(feature = "network")]
pub use http::GitHub;
pub use http::{HOSTS, Http, NetError, Reply, USER_AGENT, allowed};
pub use release::{CheckError, REPOSITORY, latest, page};
#[cfg(feature = "fake")]
pub use service::fake;
pub use service::{Command, Updater};
pub use system::{Launcher, Output, Programs};
pub use verify::{PUBLIC_KEY, VerifyError};
pub use version::Version;
