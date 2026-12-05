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
    use super::prints_and_exits;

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
}
