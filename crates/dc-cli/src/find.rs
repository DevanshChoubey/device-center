//! `dcx set <device> oppo find start`: find my earbuds, a sensitive action (rule A4). Before
//! anything is sent, `dcx` names Device, Model, Part and Effect and asks; it refuses without a
//! terminal before the device manager starts, and an answer is never taken after Ctrl-C. Only a
//! yes makes the [`Confirmation`] that `DeviceManager::find_earbuds` needs; the start is sent once
//! and never again. The session stops the sound when it closes, so `dcx` then waits for Enter, the
//! end of input or Ctrl-C and stops it itself. `oppo find stop` is an ordinary `dcx set`.

pub(crate) mod galaxy;
#[cfg(test)]
pub(crate) mod tests;

use dc_api::oppo::{FindAction, OppoSetting, find_refusal, model};
use dc_api::{
    ApiError, Confirmation, DeviceManager, DeviceSnapshot, FIND_EFFECT, Setting, Ticket,
    WriteOutcome,
};

use crate::app::App;
use crate::args::{Change, Command};
use crate::oppo::{FindArg, OppoChange, PartArg};
use crate::pair::{Interrupt, StdTerminal, Terminal, yes};
use crate::{Failure, NOT_CONFIRMED, render, select};

/// What stderr says when the start has no terminal to confirm on.
pub(crate) const NEEDS_TERMINAL: &str =
    "dcx set … oppo find start needs a terminal to confirm; nothing was sent";

/// The exit code when the person did not confirm.
const DECLINED: u8 = 2;

/// The part find my earbuds acts on: always both, the command has no side byte
/// (derived-private: PN-OPPO-420).
const FIND_PART: &str = "Both earbuds";

/// The device a `dcx` command starts find my earbuds on, if it is one: `None` for every other
/// command, a stop, and a start for one earbud (which `dcx set` refuses as usual, sending nothing).
pub(crate) fn start_of(command: &Command) -> Option<&str> {
    if let Command::Set {
        device,
        change:
            Change::Oppo {
                change:
                    OppoChange::Find {
                        action: FindArg::Start,
                        part: PartArg::Both,
                    },
            },
    } = command
    {
        Some(device)
    } else {
        None
    }
}

/// Runs the start: the device once its readings settled, the refusals of this app, then the
/// question, then the start if the answer is yes.
pub(crate) fn start(app: &App, query: &str) -> Result<u8, Failure> {
    let manager = app.own()?;
    let s = crate::settle(app, query)?;
    if select::busy(&s) {
        return Err(Failure::new(1, render::busy(&s)));
    }
    if select::refused(&s) {
        return Err(Failure::new(1, render::refused(&s)));
    }
    let Some(oppo) = model(&s) else {
        return Err(Failure::new(
            1,
            format!(
                "{} is not recognised as OPPO-family earbuds; nothing was sent.",
                render::device(&s)
            ),
        ));
    };
    if let Some(reason) = find_refusal(oppo) {
        return Err(Failure::new(
            1,
            format!(
                "{} is not rung: {reason}. Nothing was sent.",
                render::device(&s)
            ),
        ));
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Failure::new(1, format!("Cannot ask for a confirmation: {e}")))?;
    let mut terminal = StdTerminal::default();
    let mut interrupt = Interrupt::ctrl_c();
    let sent = runtime.block_on(run_start_with(
        manager,
        &s,
        &mut terminal,
        Interrupt::new(interrupt.fire()),
    ));
    let Some(ticket) = sent else {
        let _ = terminal.write_err("Nothing was sent.\n");
        return Ok(DECLINED);
    };
    match crate::wait_for_write(app, &s, &ticket)? {
        Ok(started) => runtime
            .block_on(stop_after_wait(
                manager,
                &s,
                &mut terminal,
                interrupt,
                started,
            ))
            .map_err(|e| Failure::new(1, crate::api_error(&s, &e))),
        Err(e) => Err(Failure::new(1, crate::api_error(&s, &e))),
    }
}

/// What `dcx` says once the start is answered, and its exit code. The earbuds report no ringing
/// state, so an acknowledgement is all that is known: never that they ring (rule A1).
fn outcome_line(outcome: WriteOutcome) -> (&'static str, u8) {
    match outcome {
        WriteOutcome::Confirmed => (
            "The earbuds acknowledged the start. They report no ringing state, so this cannot \
             show whether they ring. Press Enter to stop.",
            0,
        ),
        WriteOutcome::NotStored | WriteOutcome::NotConfirmed => (
            "Not confirmed: the earbuds did not acknowledge it, so they may or may not be ringing. \
             It is not sent again. Press Enter to stop.",
            NOT_CONFIRMED,
        ),
    }
}

/// Says how the start ended, waits for the person, and sends one stop. The exit code: 0 once the
/// earbuds acknowledged both, 3 when one was not acknowledged. An error is the refusal of the stop.
async fn stop_after_wait(
    m: &DeviceManager,
    s: &DeviceSnapshot,
    t: &mut impl Terminal,
    mut interrupt: Interrupt<'_>,
    started: WriteOutcome,
) -> Result<u8, ApiError> {
    let (line, start_code) = outcome_line(started);
    let _ = t.write(&format!("{line}\n"));
    tokio::select! {
        biased;
        () = interrupt.fire() => {}
        // Any line, and the end of input: nobody is left to stop them later.
        _ = t.read_line() => {}
    }
    let stop = Setting::Oppo(OppoSetting::Find(FindAction::Stop));
    match galaxy::answer(&m.set(&s.id, stop)).await {
        Ok(WriteOutcome::Confirmed) => {
            let _ = t.write("The earbuds acknowledged the stop.\n");
            Ok(start_code)
        }
        Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) => {
            let _ = t.write(&format!(
                "Not confirmed: the stop was sent, but the earbuds did not acknowledge it. If \
                 they still ring, run `dcx set {} oppo find stop`.\n",
                s.id.short()
            ));
            Ok(NOT_CONFIRMED)
        }
        Err(e) => {
            let _ = t.write_err("The stop was not sent, so the earbuds may still ring.\n");
            Err(e)
        }
    }
}

/// Asks, and only on a yes hands the start to the device manager with the confirmation: the
/// ticket of the start, or `None` when nothing was sent.
pub(crate) async fn run_start_with(
    m: &DeviceManager,
    s: &DeviceSnapshot,
    t: &mut impl Terminal,
    interrupt: Interrupt<'_>,
) -> Option<Ticket<WriteOutcome>> {
    let confirmation = confirm(s, t, interrupt).await?;
    Some(m.find_earbuds(&s.id, confirmation))
}

/// The facts the question names (rule A4).
fn facts(s: &DeviceSnapshot) -> String {
    format!(
        "Device    {}\nModel     {}\nPart      {FIND_PART}\nEffect    {FIND_EFFECT}\n",
        render::name(s),
        render::model(s)
    )
}

/// Shows the facts and asks. A [`Confirmation`] only for a typed yes; `None` for anything else,
/// the end of input, or Ctrl-C (which wins over an answer that arrives with it).
pub(crate) async fn confirm(
    s: &DeviceSnapshot,
    t: &mut impl Terminal,
    mut interrupt: Interrupt<'_>,
) -> Option<Confirmation> {
    ask(s, t, &mut interrupt).await
}

/// [`confirm`] with an interrupt the caller goes on listening to.
async fn ask(
    s: &DeviceSnapshot,
    t: &mut impl Terminal,
    interrupt: &mut Interrupt<'_>,
) -> Option<Confirmation> {
    let _ = t.write(&facts(s));
    let _ = t.write(&format!("Ring {} now? [y/N] ", render::name(s)));
    // Made as the question is shown, from the snapshot it names; dropped unless the answer is yes.
    let shown = Confirmation::shown(s, FIND_EFFECT);
    let confirmed = tokio::select! {
        biased;
        () = interrupt.fire() => false,
        line = t.read_line() => line.is_ok_and(|l| yes(&l)),
    };
    if confirmed {
        Some(shown)
    } else {
        let _ = t.write("\n");
        None
    }
}
