//! The command line.

#[cfg(feature = "replay")]
use std::path::PathBuf;

/// What `device-center` was started with.
#[derive(Debug, Clone, Default, clap::Parser)]
#[command(name = "device-center", version, about)]
pub struct Args {
    /// Recorded device sessions to run on instead of Bluetooth (the files `dcx record` writes).
    #[cfg(feature = "replay")]
    #[arg(long, num_args = 1.., value_name = "FIXTURE")]
    pub replay: Vec<PathBuf>,
}

impl Args {
    /// Whether the app runs on recordings.
    #[must_use]
    pub fn is_replay(&self) -> bool {
        #[cfg(feature = "replay")]
        return !self.replay.is_empty();
        #[cfg(not(feature = "replay"))]
        false
    }
}
