//! Finds new versions of device-center, verifies them and installs them.
//!
//! This is the only crate that uses the network, and only with its `network` feature: an HTTPS
//! GET of the latest release of this repository from GitHub, and of that release's files.
//! Nothing about the user, the computer or a device is sent.

#[cfg(unix)]
mod bundle;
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

pub use channel::{Channel, DEB_MARKER, DEB_MARKER_TEXT, Facts, Os, app_bundle, channel, facts};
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

/// What asking once found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Something else updates this copy: nothing was asked.
    Managed,
    /// The latest release, which may be older than this copy; `None` when there is only a draft
    /// or a pre-release.
    Latest(Option<Version>),
}

/// Asks once (`dcx update check`). A copy something else updates asks nothing.
///
/// # Errors
/// [`CheckError`].
pub fn ask(http: &dyn Http, channel: Channel) -> Result<Answer, CheckError> {
    if !channel.may_check() {
        return Ok(Answer::Managed);
    }
    latest(http, &std::sync::atomic::AtomicBool::new(false)).map(Answer::Latest)
}

/// How this running program was installed. Reads files: not for a UI thread.
#[must_use]
pub fn this_channel() -> Channel {
    std::env::current_exe().map_or(Channel::Managed, |exe| channel(&facts(&exe)))
}

/// [`ask`] GitHub itself.
///
/// # Errors
/// [`CheckError`].
#[cfg(feature = "network")]
pub fn ask_github() -> Result<Answer, CheckError> {
    ask(&GitHub::default(), this_channel())
}

/// The engine of this running program: GitHub, the system's programs, the built-in key.
/// Reads files: not for a UI thread ([`Updater::start`] runs it on its own).
#[cfg(feature = "network")]
#[must_use]
pub fn system_engine(
    current: Version,
    state_dir: Option<std::path::PathBuf>,
    automatic: bool,
    clock: dc_core::Clock,
) -> Engine {
    let exe = std::env::current_exe().unwrap_or_default();
    let config = Config {
        current,
        // A program that cannot find itself is left alone.
        channel: if exe.as_os_str().is_empty() {
            Channel::Managed
        } else {
            channel(&facts(&exe))
        },
        arch: std::env::consts::ARCH.to_owned(),
        public_key: PUBLIC_KEY.map(str::to_owned),
        state_dir,
        exe,
    };
    Engine::new(
        config,
        Box::new(GitHub::default()),
        Box::new(Programs),
        clock,
        automatic,
    )
}
