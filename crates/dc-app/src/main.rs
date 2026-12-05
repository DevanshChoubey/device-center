#![cfg_attr(windows, windows_subsystem = "windows")]
//! `device-center`, the desktop app.

use std::io::Write as _;
use std::process::ExitCode;

fn main() -> ExitCode {
    // The GUI subsystem has no console: a parse error, `--help` and `--version` print to the
    // parent's.
    let args = match dc_app::args::Args::parse_or_tell(std::env::args_os(), || {
        if cfg!(windows) {
            let _ = dc_api::attach_parent_console();
        }
    }) {
        Ok(args) => args,
        Err(e) => e.exit(),
    };
    match dc_app::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(std::io::stderr().lock(), "device-center could not run: {e}");
            ExitCode::FAILURE
        }
    }
}
