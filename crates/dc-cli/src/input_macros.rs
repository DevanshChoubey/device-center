//! `dcx input macros`: the macros a mouse stores and plays by itself.

use clap::Subcommand;
use dc_api::input_devices::{
    self, InputDevices, InputMacros, InputSnapshot, Macro, MacroEnd, MacroId, MacroPlay, MacroStep,
    MacroThere, MacroUse, StoredMacro, macro_step, macro_step_word,
};
use dc_core::Reading;

use crate::input::{failed, find, now};
use crate::input_keys::{key_of, read as read_keys};
use crate::render_input::line;
use crate::select::MIN_PREFIX;
use crate::{Failure, NOT_CONFIRMED, USAGE, say};

/// Said with every macro that is stored: as on the page of the app.
const NOTES: &str = "It is stored in the mouse and works without Device Center, also on another computer. Some games \
                     forbid macros and can ban you for them. The maker's program may write over it. Anyone who has \
                     the mouse can play it, so do not put a password in it.";

/// What to do with the macros of a mouse.
#[derive(Debug, Subcommand)]
pub(crate) enum MacrosCommand {
    /// Store a new macro in the mouse and give it to a button. The macro is read back first; the button changes only when
    /// the mouse gave all of it back.
    Store {
        /// The button, as for `dcx input key`.
        button: String,
        /// The steps: a key with what is held with it, as for `dcx input key`, or `mouse-left` and so on, each pressed and let
        /// go. Then, if you like, a colon and the wait after it in milliseconds: `ctrl+c:50 alt+tab:200 ctrl+v`.
        #[arg(required = true, value_parser = step_of)]
        steps: Vec<MacroStep>,
        /// What you call it. The mouse does not store the name.
        #[arg(long, default_value = "Macro")]
        name: String,
        /// How often it is played at one press, 1 to 20.
        #[arg(long, default_value_t = 1, conflicts_with = "while_held")]
        times: u8,
        /// Play it again and again while the button is held. It does not hold a key down.
        #[arg(long)]
        while_held: bool,
    },
    /// Give a button a macro that `dcx` or the app stored in this mouse before.
    Give {
        /// The button, as for `dcx input key`.
        button: String,
        /// The start of the id of the macro, or its exact name.
        r#macro: String,
    },
    /// Show what a macro presses that `dcx` or the app stored.
    Show {
        /// The start of its id, or its exact name.
        r#macro: String,
    },
    /// Delete a macro from the mouse that `dcx` or the app stored there, and that no button plays. Macros of other programs
    /// are never deleted.
    Delete {
        /// The start of its id, or its exact name.
        r#macro: String,
        /// Delete it. Without this, only what would be done is shown.
        #[arg(long)]
        yes: bool,
    },
    /// Take a macro from the list that is not in the mouse any more, with its keys, which are kept only here. Nothing is sent
    /// to the mouse.
    Forget {
        /// The start of its id, or its exact name.
        r#macro: String,
        /// Forget it. Without this, only what would be done is shown.
        #[arg(long)]
        yes: bool,
    },
}

pub(crate) fn step_of(text: &str) -> Result<MacroStep, String> {
    macro_step(text).ok_or_else(|| {
        "not a step of a macro; give a key such as ctrl+c, or ctrl+c:50 to wait 50 ms after it"
            .to_owned()
    })
}

/// `dcx input macros`.
pub(crate) fn macros(
    devices: &InputDevices,
    device: &str,
    command: Option<&MacrosCommand>,
    json: bool,
) -> Result<u8, Failure> {
    let device = find(devices, device)?;
    let id = device.peripheral.id;
    match command {
        None => show_all(devices, device, json),
        Some(MacrosCommand::Store {
            button,
            steps,
            name,
            times,
            while_held,
        }) => {
            let play = if *while_held {
                MacroPlay::WhileHeld
            } else {
                MacroPlay::Times(*times)
            };
            let new = Macro::new(steps.clone(), play);
            let new = new.map_err(|e| Failure::new(USAGE, sentence(&e.to_string())))?;
            let button = key_of(&read_keys(devices, &device)?, button)?;
            read(devices, &device)?;
            let end = devices.store_macro(id, button, name, new).wait();
            tell(devices, device, &end.map_err(|e| failed(&e))?, true, json)
        }
        Some(MacrosCommand::Give { button, r#macro }) => {
            let button = key_of(&read_keys(devices, &device)?, button)?;
            let has = read(devices, &device)?;
            let given = named(&has, r#macro)?.id;
            let end = devices.give_macro(id, button, given).wait();
            tell(devices, device, &end.map_err(|e| failed(&e))?, true, json)
        }
        Some(MacrosCommand::Show { r#macro }) => {
            let has = read(devices, &device)?;
            let one = named(&has, r#macro)?;
            say(&described(one))?;
            for step in one.made_of.steps() {
                say(&format!("  {}", macro_step_word(*step)))?;
            }
            Ok(0)
        }
        Some(MacrosCommand::Delete { r#macro, yes }) => {
            let has = read(devices, &device)?;
            let one = named(&has, r#macro)?;
            let which = one.id;
            if !*yes {
                let name = device.peripheral.name.as_deref().unwrap_or("this mouse");
                say(&format!(
                    "Device: {name}\nPart: the macro {}\nEffect: it is deleted from the mouse\nStays as it is: every \
                     button, the other macros\nNothing was changed. Add --yes to delete it.",
                    described(one)
                ))?;
                return Ok(0);
            }
            let end = devices.delete_macro(id, which).wait();
            tell(devices, device, &end.map_err(|e| failed(&e))?, false, json)
        }
        Some(MacrosCommand::Forget { r#macro, yes }) => {
            let has = read(devices, &device)?;
            let one = named(&has, r#macro)?;
            let which = one.id;
            if !*yes {
                let name = device.peripheral.name.as_deref().unwrap_or("this mouse");
                say(&format!(
                    "Device: {name}\nPart: the entry {}\nEffect: it is gone from this list, with its keys, which are kept only \
                     here\nStays as it is: everything in the mouse\nNothing was changed. Add --yes to forget it.",
                    described(one)
                ))?;
                return Ok(0);
            }
            let end = devices.forget_macro(id, which).wait();
            tell(devices, device, &end.map_err(|e| failed(&e))?, false, json)
        }
    }
}

fn read(devices: &InputDevices, device: &InputSnapshot) -> Result<InputMacros, Failure> {
    let read = devices.read_macros(device.peripheral.id).wait();
    read.map_err(|e| failed(&e))?;
    match now(devices, device.clone()).macros {
        Some(Reading::Value { value, .. }) => Ok(value),
        Some(Reading::Unsupported { reason }) => Err(Failure::new(1, sentence(&reason))),
        Some(Reading::Error(_)) | None => Err(Failure::new(1, "The mouse gave no answer.")),
    }
}

fn sentence(text: &str) -> String {
    format!("{}.", crate::capitalised(text))
}

fn show_all(devices: &InputDevices, device: InputSnapshot, json: bool) -> Result<u8, Failure> {
    let has = read(devices, &device);
    let device = now(devices, device);
    if json {
        say(&input_devices::json_device(&device))?;
        return has.map(|_| 0);
    }
    say(&line(&device))?;
    let has = has?;
    for one in &has.stored {
        say(&format!("  {}", described(one)))?;
    }
    say(&format!(
        "  Macros from other programs: {}\n  Room for {} more of {}",
        has.others, has.free, has.most
    ))?;
    if has.unread {
        say(
            "  The mouse does not tell for certain which places are free, so none that is in doubt is used.",
        )?;
    }
    if let Some(text) = device.macros_not_tried() {
        say(&text)?;
    }
    Ok(0)
}

/// A macro on one line, without what it presses.
fn described(one: &StoredMacro) -> String {
    let steps = one.made_of.steps().len();
    let steps = if steps == 1 {
        "1 key".to_owned()
    } else {
        format!("{steps} keys")
    };
    let plays = match one.made_of.play() {
        MacroPlay::Times(1) => String::new(),
        MacroPlay::Times(times) => format!(", {times} times"),
        MacroPlay::WhileHeld => ", again and again while the button is held".to_owned(),
    };
    let there = match (one.there, &*one.on) {
        (MacroThere::Part, _) => "only a part of it is in the mouse".to_owned(),
        (MacroThere::Other, _) => "something else is in its place now".to_owned(),
        (MacroThere::Gone, _) => "it is not in this mouse any more".to_owned(),
        (MacroThere::Whole, []) => "no button has it".to_owned(),
        (MacroThere::Whole, on) => {
            let on: Vec<String> = on.iter().copied().map(button).collect();
            on.join(", ")
        }
    };
    let id: String = one.id.to_string().chars().take(8).collect();
    format!("{id}  {}: {steps}{plays}; {there}", one.name)
}

fn button(MacroUse { profile, position }: MacroUse) -> String {
    if profile == 0 {
        // What the mouse does now, and has not stored.
        format!("on #{} for now", position.0)
    } else {
        format!("on #{} in profile {profile}", position.0)
    }
}

/// The macro of ours that `query` names.
fn named<'a>(has: &'a InputMacros, query: &str) -> Result<&'a StoredMacro, Failure> {
    let start = query.to_ascii_lowercase();
    let is = |id: MacroId| start.len() >= MIN_PREFIX && id.to_string().starts_with(&start);
    let mut found = has.stored.iter().filter(|m| m.name == query || is(m.id));
    match (found.next(), found.next()) {
        (Some(one), None) => Ok(one),
        (Some(_), Some(_)) => Err(Failure::new(
            USAGE,
            format!("\"{query}\" matches several macros. Give the start of the id instead."),
        )),
        (None, _) => Err(Failure::new(
            USAGE,
            format!(
                "\"{query}\" is not a macro that was stored from here. `dcx input macros <device>` shows them."
            ),
        )),
    }
}

/// Says how a change ended.
fn tell(
    devices: &InputDevices,
    device: InputSnapshot,
    end: &MacroEnd,
    stored: bool,
    json: bool,
) -> Result<u8, Failure> {
    let device = now(devices, device);
    let (text, code) = match end {
        MacroEnd::Done if stored => (format!("Confirmed. {NOTES}"), 0),
        MacroEnd::Done => ("Confirmed".to_owned(), 0),
        MacroEnd::NotKept => (
            "Not confirmed: the mouse gave something else back than it was given. No button was changed. What is \
             there may still take a place."
                .to_owned(),
            NOT_CONFIRMED,
        ),
        MacroEnd::CutOff => (
            "Not confirmed: the mouse could not be asked any more. No button was changed. A part of the macro may \
             be in the mouse."
                .to_owned(),
            NOT_CONFIRMED,
        ),
        MacroEnd::ButtonNotConfirmed => (
            "The macro is in the mouse, but the mouse did not confirm the button. `dcx input keys <device>` shows \
             what it does."
                .to_owned(),
            NOT_CONFIRMED,
        ),
        MacroEnd::ButtonRefused(why) => (
            format!(
                "The macro is in the mouse, but the button was not changed: {why}. Nothing plays the macro yet; \
                 `dcx input macros <device>` shows it."
            ),
            NOT_CONFIRMED,
        ),
    };
    if json {
        say(&input_devices::json_macro_outcome(&device, end))?;
    } else {
        say(&text)?;
        if let Some(text) = device.macros_not_tried().filter(|_| stored) {
            say(&text)?;
        }
    }
    Ok(code)
}
