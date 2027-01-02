//! The command line.

#[cfg(feature = "replay")]
use std::path::PathBuf;

/// The argument that only gives the buttons back ([`crate::give_back_buttons`]).
pub const GIVE_BACK_BUTTONS: &str = "--give-back-buttons";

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
    /// Start again after an update: waits for the copy that installed it to end (the app's own).
    #[arg(long, hide = true)]
    pub after_update: bool,
    /// Give the buttons of mice back once the program that started this one is gone (the app's own).
    #[arg(long, hide = true)]
    pub give_back_buttons: bool,
    /// Write diagnostics to stderr at this level (off by default): device-center's own, and the
    /// renderer's (frames, surface errors, the GPU adapter). Bluetooth addresses and device
    /// names are never logged.
    #[arg(long, value_enum, value_name = "LEVEL")]
    pub log: Option<LogLevel>,
}

/// How much `--log` writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum LogLevel {
    /// Errors only.
    Error,
    /// Warnings and errors, including a window that has drawn no frame for a while.
    Warn,
    /// Also the GPU adapter and every frame the renderer could not draw.
    Info,
    /// Also the window's focus and visibility, and a summary of passes every 30 s.
    Debug,
}

impl Args {
    /// Parses `args` (program name first). When clap has text to print instead (a parse error,
    /// `--help`, `--version`), `before_print` runs first, so the Windows build can attach the
    /// parent's console and the text is seen; the error is returned for the caller to print.
    ///
    /// # Errors
    /// Clap's error or message for `args`.
    pub fn parse_or_tell<I, T>(args: I, before_print: impl FnOnce()) -> Result<Self, clap::Error>
    where
        I: IntoIterator<Item = T>,
        T: Into<std::ffi::OsString> + Clone,
    {
        <Self as clap::Parser>::try_parse_from(args).inspect_err(|_| before_print())
    }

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

    // Pre-carry minor 4: a parse error printed by a GUI-subsystem build on Windows is invisible
    // unless the console is attached first. The console is attached exactly when clap has text
    // to print.
    #[test]
    fn a_parse_error_attaches_before_it_is_printed() {
        for args in [
            &["device-center", "--bogus"][..],
            &["device-center", "--help"],
            &["device-center", "-h"],
            &["device-center", "--version"],
            &["device-center", "-V"],
            // After `--` every argument is a value, and `Args` takes no values without a flag:
            // clap prints an error, so the console is attached.
            &["device-center", "--", "--help"],
        ] {
            let mut attached = false;
            let parsed = Args::parse_or_tell(args.iter().copied(), || attached = true);
            assert!(parsed.is_err(), "{args:?}");
            assert!(attached, "{args:?}");
        }
        let mut attached = false;
        let parsed = Args::parse_or_tell(["device-center", "--tray"], || attached = true);
        assert!(parsed.unwrap().tray);
        assert!(!attached);
    }

    #[test]
    fn arguments_that_parse_do_not_attach() {
        let mut fine = vec![
            &["device-center"][..],
            // The program name is not a flag.
            &["--help"],
        ];
        if cfg!(feature = "replay") {
            fine.push(&["device-center", "--replay", "a.txt"]);
        }
        for args in fine {
            let mut attached = false;
            let parsed = Args::parse_or_tell(args.iter().copied(), || attached = true);
            assert!(parsed.is_ok(), "{args:?}");
            assert!(!attached, "{args:?}");
        }
    }

    #[test]
    fn the_log_is_off_unless_asked_for() {
        assert_eq!(Args::try_parse_from(["device-center"]).unwrap().log, None);
        for (arg, level) in [
            ("error", LogLevel::Error),
            ("warn", LogLevel::Warn),
            ("info", LogLevel::Info),
            ("debug", LogLevel::Debug),
        ] {
            let args = Args::try_parse_from(["device-center", "--log", arg]).unwrap();
            assert_eq!(args.log, Some(level));
        }
        assert!(Args::try_parse_from(["device-center", "--log", "trace"]).is_err());
        assert!(Args::try_parse_from(["device-center", "--log"]).is_err());
    }

    #[test]
    fn the_autostart_entrys_argument_starts_in_the_tray() {
        let args =
            Args::try_parse_from(["device-center", dc_api::desktop::login::TRAY_ARG]).unwrap();
        assert!(args.tray);
        assert!(!Args::try_parse_from(["device-center"]).unwrap().tray);
    }
}
