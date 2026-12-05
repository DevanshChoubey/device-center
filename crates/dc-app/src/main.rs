#![cfg_attr(windows, windows_subsystem = "windows")]
//! `device-center`, the desktop app.

use std::io::Write as _;
use std::process::ExitCode;

fn main() -> ExitCode {
    // The GUI subsystem has no console: print `--help` and `--version` to the parent's.
    if cfg!(windows) && dc_app::args::prints_and_exits(std::env::args_os()) {
        let _ = dc_api::attach_parent_console();
    }
    // A parse error (or `--help` and `--version`) prints to the parent's console on Windows too.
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
