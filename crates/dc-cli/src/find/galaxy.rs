//! `dcx set <device> find start`: find my earbuds on Galaxy Buds. The question is the one of
//! `oppo find start` (rule A4). The earbuds beep only while `dcx` runs: the session stops them when
//! it closes, so after the start `dcx` waits for Enter, the end of input or Ctrl-C and then stops
//! them itself. A `dcx` that is killed cannot; `dcx set <device> find stop` does it then.

#[cfg(test)]
mod tests;

use std::time::Duration;

use dc_api::oppo::FindAction;
use dc_api::{
    ApiError, DeviceManager, DeviceSnapshot, GalaxyFeature, GalaxySetting, Setting, Ticket,
    WriteOutcome, galaxy_can_set_feature,
};

use super::{DECLINED, ask};
use crate::app::App;
use crate::args::{Change, Command};
use crate::args_galaxy::GalaxyChange;
use crate::oppo::FindArg;
use crate::pair::{Interrupt, StdTerminal, Terminal};
use crate::{Failure, NOT_CONFIRMED, render, select};

/// What stderr says when the start has no terminal to confirm on.
pub(crate) const NEEDS_TERMINAL: &str =
    "dcx set … find start needs a terminal to confirm; nothing was sent";

/// How often the answer of a request is looked for.
const POLL: Duration = Duration::from_millis(20);

/// The device a `dcx` command starts find my earbuds on, if it is a Galaxy start.
pub(crate) fn start_of(command: &Command) -> Option<&str> {
    if let Command::Set {
        device,
        change: Change::Galaxy(GalaxyChange::Find {
            action: FindArg::Start,
        }),
    } = command
    {
        Some(device)
    } else {
        None
    }
}

/// Runs the start: the refusals of this app, the question, the start, and the stop.
pub(crate) fn start(app: &App, query: &str) -> Result<u8, Failure> {
    let manager = app.own()?;
    let s = crate::settle(app, query)?;
    if select::busy(&s) {
        return Err(Failure::new(1, render::busy(&s)));
    }
    if let Err(refusal) = galaxy_can_set_feature(&s, GalaxyFeature::Find) {
        return Err(Failure::new(
            1,
            format!(
                "{} is not rung. {} Nothing was sent.",
                render::device(&s),
                refusal.reason()
            ),
        ));
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Failure::new(1, format!("Cannot ask for a confirmation: {e}")))?;
    let mut terminal = StdTerminal::default();
    runtime
        .block_on(run_with(manager, &s, &mut terminal, Interrupt::ctrl_c()))
        .map_err(|e| Failure::new(1, crate::api_error(&s, &e)))
}

/// Asks, starts the beeping on a yes, waits for the person, stops it. The exit code: 0 once the
/// earbuds said they stopped, 3 when they did not say so, 2 when nothing was sent. An error is the
/// refusal of the start or of the stop.
async fn run_with(
    m: &DeviceManager,
    s: &DeviceSnapshot,
    t: &mut impl Terminal,
    mut interrupt: Interrupt<'_>,
) -> Result<u8, ApiError> {
    let Some(confirmation) = ask(s, t, &mut interrupt).await else {
        let _ = t.write_err("Nothing was sent.\n");
        return Ok(DECLINED);
    };
    // Whatever it answers, it is never known that they ring: these earbuds confirm no start (rule A1).
    let _: WriteOutcome = answer(&m.find_earbuds(&s.id, confirmation)).await?;
    let _ = t.write(
        "The start was sent. These earbuds do not confirm it, so this cannot show whether they \
         beep.\nPress Enter to stop. They are also stopped if they report being worn.\n",
    );
    tokio::select! {
        biased;
        () = interrupt.fire() => {}
        // Any line, and the end of input: nobody is left to stop them later.
        _ = t.read_line() => {}
    }
    let stop = Setting::Galaxy(GalaxySetting::Find(FindAction::Stop));
    let stopped = match answer(&m.set(&s.id, stop)).await {
        Ok(outcome) => outcome,
        Err(e) => {
            let _ = t.write_err("The stop was not sent, so the earbuds may still beep.\n");
            return Err(e);
        }
    };
    let (line, code) = match stopped {
        WriteOutcome::Confirmed => ("The earbuds say they stopped.\n".to_owned(), 0),
        WriteOutcome::NotStored | WriteOutcome::NotConfirmed => (
            format!(
                "Not confirmed: the stop was sent, but the earbuds did not say they stopped. If \
                 they still beep, run `dcx set {} find stop`.\n",
                s.id.short()
            ),
            NOT_CONFIRMED,
        ),
    };
    let _ = t.write(&line);
    Ok(code)
}

/// The answer to a request, without blocking the thread the terminal is read on.
pub(super) async fn answer(ticket: &Ticket<WriteOutcome>) -> Result<WriteOutcome, ApiError> {
    loop {
        if let Some(answer) = ticket.poll() {
            return answer;
        }
        tokio::time::sleep(POLL).await;
    }
}
