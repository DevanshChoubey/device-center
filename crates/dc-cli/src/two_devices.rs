//! `dcx set <device> bose multipoint off`: a sensitive action (rule A4), because it disconnects the other device and
//! that can be this computer. And `galaxy-setting siren-detection off`: a safety feature. `dcx` names Device, Model, Part and Effect and asks; only a yes sends it.

#[cfg(test)]
mod tests;

use dc_api::bose::bose_asks_first;
use dc_api::{DeviceSnapshot, Setting, galaxy_asks_first};

use crate::pair::{Interrupt, StdTerminal, Terminal, yes};
use crate::{Failure, USAGE, render};

/// What stderr says when there is no terminal to confirm on.
const NEEDS_TERMINAL: &str =
    "dcx set … bose multipoint off needs a terminal to confirm; nothing was sent";
/// The same for siren detection.
const SIREN_NEEDS_TERMINAL: &str =
    "dcx set … galaxy-setting siren-detection off needs a terminal to confirm; nothing was sent";

/// Whether `setting` may be sent to `s` now: at once when there is nothing to ask, else after a yes.
pub(crate) fn may_send(s: &DeviceSnapshot, setting: Setting) -> Result<bool, Failure> {
    let Some((part, effect)) = asked(s, setting) else {
        return Ok(true);
    };
    let mut terminal = StdTerminal::default();
    if !terminal.is_tty() {
        let why = if part == SIREN {
            SIREN_NEEDS_TERMINAL
        } else {
            NEEDS_TERMINAL
        };
        return Err(Failure::new(USAGE, why));
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| Failure::new(1, format!("Cannot ask for a confirmation: {e}")))?;
    Ok(
        runtime
            .block_on(async { ask(s, (part, effect), &mut terminal, Interrupt::ctrl_c()).await }),
    )
}

const TWO_DEVICES: &str = "Multipoint (two devices at once)";
const SIREN: &str = "Siren detection (both earbuds)";

/// The part a change is about and what it does, for a change that is asked about first.
fn asked(s: &DeviceSnapshot, setting: Setting) -> Option<(&'static str, &'static str)> {
    if let Setting::Bose(change) = setting {
        Some((TWO_DEVICES, bose_asks_first(s, change)?))
    } else if let Setting::Galaxy(change) = &setting {
        Some((SIREN, galaxy_asks_first(s, change)?))
    } else {
        None
    }
}

/// Shows the facts and asks. True only for a typed yes; Ctrl-C wins over an answer that arrives with it.
async fn ask(
    s: &DeviceSnapshot,
    (part, effect): (&str, &str),
    t: &mut impl Terminal,
    mut interrupt: Interrupt<'_>,
) -> bool {
    let name = render::name(s);
    let _ = t.write(&format!(
        "Device    {name}\nModel     {}\nPart      {part}\nEffect    {effect}\n\
         Turn it off on {name} now? [y/N] ",
        render::model(s)
    ));
    let confirmed = tokio::select! {
        biased;
        () = interrupt.fire() => false,
        line = t.read_line() => line.is_ok_and(|l| yes(&l)),
    };
    if !confirmed {
        let _ = t.write("\n");
        let _ = t.write_err("Nothing was sent.\n");
    }
    confirmed
}
