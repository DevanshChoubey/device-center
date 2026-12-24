//! `dcx check`: which step between this computer and a device fails. The report is the app's
//! (`dc_api::check`), and goes to stdout alone, so it can be sent to a file as it is.

use std::io::Write as _;

use dc_api::check::Report;

use crate::app::App;
use crate::{Failure, api_error, find, render};

/// Checks the device `query` names and prints the report. The exit code is 0 only when all is well.
pub(crate) fn check(app: &App, query: &str) -> Result<u8, Failure> {
    let device = find(app, query)?;
    announce(&render::device(&device));
    match app.manager.check(&device.id).wait() {
        Ok(report) => print(&report),
        Err(e) => Err(Failure::new(1, api_error(&device, &e))),
    }
}

/// Says on stderr that `device` is being checked: its name stays on the screen, out of the report.
pub(crate) fn announce(device: &str) {
    let doing = format!("Checking {device}. This takes up to 30 seconds and changes nothing…");
    let _ = writeln!(std::io::stderr().lock(), "{doing}");
}

/// Prints `report`.
pub(crate) fn print(report: &Report) -> Result<u8, Failure> {
    write!(std::io::stdout().lock(), "{}", report.text)?;
    Ok(u8::from(!report.well))
}
