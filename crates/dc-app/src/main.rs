#![cfg_attr(windows, windows_subsystem = "windows")]
//! `device-center`, the desktop app.

use std::io::Write as _;
use std::process::ExitCode;

use clap::Parser as _;

fn main() -> ExitCode {
    // The GUI subsystem has no console: print `--help` and `--version` to the parent's.
    if cfg!(windows) && dc_app::args::prints_and_exits(std::env::args_os()) {
        let _ = dc_api::attach_parent_console();
    }
    let args = dc_app::args::Args::parse();
    match dc_app::run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let _ = writeln!(std::io::stderr().lock(), "device-center could not run: {e}");
            ExitCode::FAILURE
        }
    }
}
