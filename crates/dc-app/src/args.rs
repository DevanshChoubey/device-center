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
    /// Start in the tray, with no window (what open at login starts). With the tray switch off,
    /// or no tray, the window opens as usual.
    #[arg(long)]
    pub tray: bool,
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

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    #[test]
    fn the_autostart_entrys_argument_starts_in_the_tray() {
        let args =
            Args::try_parse_from(["device-center", dc_api::desktop::login::TRAY_ARG]).unwrap();
        assert!(args.tray);
        assert!(!Args::try_parse_from(["device-center"]).unwrap().tray);
    }
}
