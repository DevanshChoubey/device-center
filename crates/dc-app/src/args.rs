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

/// Whether `args` (as from `std::env::args_os`, program name first) ask only for text that is
/// printed and then the process exits: `--help`, `-h`, `--version` or `-V`. Arguments after a
/// bare `--` are not flags. The Windows build uses it to attach to the parent console before
/// clap prints.
#[must_use]
pub fn prints_and_exits<I>(args: I) -> bool
where
    I: IntoIterator,
    I::Item: AsRef<std::ffi::OsStr>,
{
    for arg in args.into_iter().skip(1) {
        let arg = arg.as_ref();
        if arg == "--" {
            return false;
        }
        if arg == "--help" || arg == "-h" || arg == "--version" || arg == "-V" {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use super::*;

    #[test]
    fn help_and_version_flags_print_and_exit() {
        assert!(prints_and_exits(["device-center", "--help"]));
        assert!(prints_and_exits(["device-center", "-h"]));
        assert!(prints_and_exits(["device-center", "--version"]));
        assert!(prints_and_exits(["device-center", "-V"]));
    }

    #[test]
    fn other_arguments_do_not() {
        assert!(!prints_and_exits(["device-center"]));
        assert!(!prints_and_exits(["device-center", "--replay", "a.txt"]));
        // The program name is not a flag, and flags after `--` are values.
        assert!(!prints_and_exits(["--help"]));
        assert!(!prints_and_exits(["device-center", "--", "--help"]));
    }

    // Pre-carry minor 4: a parse error printed by a GUI-subsystem build on Windows is invisible
    // unless the console is attached first.
    #[test]
    fn a_parse_error_attaches_before_it_is_printed() {
        for args in [
            &["device-center", "--bogus"][..],
            &["device-center", "--help"],
            &["device-center", "--version"],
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
    fn the_autostart_entrys_argument_starts_in_the_tray() {
        let args =
            Args::try_parse_from(["device-center", dc_api::desktop::login::TRAY_ARG]).unwrap();
        assert!(args.tray);
        assert!(!Args::try_parse_from(["device-center"]).unwrap().tray);
    }
}
