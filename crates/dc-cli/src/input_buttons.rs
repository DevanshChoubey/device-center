//! `dcx input buttons`: which buttons of a Logitech mouse can do actions, and which action each does. The app does
//! them while it runs; `dcx` only writes down the choice, and asks the mouse which buttons it has.

use std::time::{Duration, Instant};

use clap::Subcommand;
use dc_api::actions;
use dc_api::button_actions::ButtonActions;
use dc_api::input_devices::InputDevices;
use dc_api::input_devices::buttons::{ButtonInfo, ButtonsState, app_runs};
use dc_core::DeviceId;
use dc_core::buttons::ButtonMove;

use crate::input::find;
use crate::{Failure, USAGE, app, say};

/// How long the mouse is waited for.
const LIMIT: Duration = Duration::from_secs(10);
const NOT_TRIED: &str = "Nobody is known to have tried this on your model.";

const RUNNING: &str = "Device Center is running: change the buttons there, or quit it first.";

#[derive(Debug, Subcommand)]
pub(crate) enum ButtonsCommand {
    /// The buttons the mouse says it has, and what is chosen for each.
    List {
        /// What is chosen for this program when it is in front.
        #[arg(long)]
        program: Option<String>,
    },
    /// Give one way of a button actions of Device Center, done one after the other, or `nothing`.
    Set {
        /// The button, by its name from `list` or its number, such as 0x52.
        button: String,
        /// `press`, or `up`, `down`, `left`, `right` while the button is held.
        way: String,
        /// The names of the actions (`dcx action list`) in their order, or `nothing`.
        #[arg(required = true, num_args = 1..)]
        actions: Vec<String>,
        /// Only while this program is in front.
        #[arg(long)]
        program: Option<String>,
    },
    /// Take the buttons of a program away, or every button of the mouse.
    Clear {
        /// Only this program's.
        #[arg(long)]
        program: Option<String>,
    },
}

/// Runs the command.
pub(crate) fn run(
    devices: &InputDevices,
    query: &str,
    command: Option<&ButtonsCommand>,
) -> Result<u8, Failure> {
    let device = find(devices, query)?;
    let id = device.peripheral.id;
    let name = device.peripheral.name.clone().unwrap_or_default();
    let dir = app::data_dir()?;
    let changes = matches!(
        command,
        Some(ButtonsCommand::Set { .. } | ButtonsCommand::Clear { .. })
    );
    // The app holds what was chosen while it runs, and would write over a change made beside it.
    if changes && app_runs(&dir) {
        return Err(Failure::new(1, RUNNING));
    }
    let state = asked(devices, id)?;
    let mut kept = ButtonActions::load(&dir)
        .map_err(|e| Failure::new(1, format!("What was chosen cannot be read: {e}")))?;
    match command {
        None => list(&kept, id, &state, None),
        Some(ButtonsCommand::List { program }) => list(&kept, id, &state, program.as_deref()),
        Some(ButtonsCommand::Set {
            button,
            way,
            actions: named,
            program,
        }) => {
            let info = button_of(&state, button)?;
            let way = ButtonMove::of_word(way)
                .ok_or_else(|| Failure::new(USAGE, "The way is press, up, down, left or right."))?;
            if way.moves() && !info.movement {
                return Err(Failure::new(
                    USAGE,
                    format!("{} cannot be held and moved.", info.name),
                ));
            }
            let mut steps = named.clone();
            if steps == ["nothing"] {
                steps.clear();
            }
            if !steps.is_empty() {
                let library = actions::load(&dir)
                    .map_err(|e| Failure::new(1, format!("The actions cannot be read: {e}")))?;
                for step in &steps {
                    if library.get(step).is_none() {
                        let why =
                            format!("There is no action called {step}. See `dcx action list`.");
                        return Err(Failure::new(USAGE, why));
                    }
                }
            }
            kept.set(id, &name, program.as_deref(), (info.button, way), &steps)
                .map_err(|e| Failure::new(USAGE, e.to_string()))?;
            save(&kept, &dir)?;
            say(&format!(
                "Kept. It works while Device Center is running. {NOT_TRIED}"
            ))?;
            Ok(0)
        }
        Some(ButtonsCommand::Clear { program }) => {
            if let Some(program) = program {
                kept.remove_program(id, program);
            } else {
                kept.remove_mouse(id);
            }
            save(&kept, &dir)?;
            say("Taken away.")?;
            Ok(0)
        }
    }
}

fn save(kept: &ButtonActions, dir: &std::path::Path) -> Result<(), Failure> {
    kept.save(dir)
        .map_err(|e| Failure::new(1, format!("It cannot be saved: {e}")))
}

/// Asks the mouse which buttons it has.
fn asked(devices: &InputDevices, id: DeviceId) -> Result<ButtonsState, Failure> {
    devices.list_buttons(id);
    let until = Instant::now().checked_add(LIMIT);
    loop {
        let state = devices.button_states().remove(&id);
        if let Some(state) = state {
            if !state.buttons.is_empty() {
                return Ok(state);
            }
            if let Some(problem) = state.problem {
                return Err(Failure::new(1, problem));
            }
        }
        if until.is_some_and(|u| Instant::now() >= u) {
            return Err(Failure::new(
                1,
                "This is not a Logitech mouse that is on, or it did not answer.",
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

fn button_of<'a>(state: &'a ButtonsState, wanted: &str) -> Result<&'a ButtonInfo, Failure> {
    let number = wanted
        .strip_prefix("0x")
        .and_then(|h| u16::from_str_radix(h, 16).ok());
    state
        .buttons
        .iter()
        .find(|b| Some(b.button) == number || b.name.eq_ignore_ascii_case(wanted))
        .ok_or_else(|| {
            Failure::new(
                USAGE,
                format!("No button is called {wanted}. `list` shows them."),
            )
        })
}

fn list(
    kept: &ButtonActions,
    id: DeviceId,
    state: &ButtonsState,
    program: Option<&str>,
) -> Result<u8, Failure> {
    let set = kept.effective(id, program);
    for b in &state.buttons {
        let chosen: Vec<String> = ButtonMove::ALL
            .into_iter()
            .filter_map(|way| {
                let all = set.get(&(b.button, way))?;
                Some(format!("{}: {}", way.word(), all.join(" then ")))
            })
            .collect();
        let does = if chosen.is_empty() {
            "does what it always does".to_owned()
        } else {
            chosen.join(", ")
        };
        let moves = if b.movement {
            " (can be held and moved)"
        } else {
            ""
        };
        say(&format!("0x{:02X} {}{moves}: {does}", b.button, b.name))?;
    }
    let programs = kept.programs(id);
    if !programs.is_empty() {
        say(&format!("For a program: {}.", programs.join(", ")))?;
    }
    say(&format!(
        "The left and right button are never given to an action. {NOT_TRIED}"
    ))?;
    Ok(0)
}
