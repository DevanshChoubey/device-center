#![cfg_attr(windows, windows_subsystem = "windows")]
//! `device-center`, the desktop app.

use std::io::Write as _;
use std::process::ExitCode;

use clap::Parser as _;

fn main() -> ExitCode {
    let args = dc_app::args::Args::parse();
    match dc_app::run(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(std::io::stderr().lock(), "device-center could not run: {e}");
            ExitCode::FAILURE
        }
    }
}
