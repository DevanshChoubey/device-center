//! `dcx action …`: what a mouse button or a key can do (`dc_api::actions`). The app and `dcx` keep the actions in one file.
//! They are made in the app.
//!
//! `list`, `show`, `export` and `import` do nothing of what an action does. `run` does one here, also while the app runs: only
//! one is done at a time on this computer. A text and what a program is started with are printed only by `show` and `import`.

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use clap::Subcommand;
use dc_api::actions::{
    self, Action, ActionKey, Does, Ended, Library, Now, Open, Playing, StoreError, Use,
};
use serde_json::{Value, json};

use crate::app;
use crate::args::Cli;
use crate::scene::{self, SceneCommand, SceneKind};
use crate::{Failure, USAGE, say};

/// How often the action that is done is looked at.
const LOOK: Duration = Duration::from_millis(20);

/// What to do with the actions.
#[derive(Debug, Subcommand)]
pub(crate) enum ActionCommand {
    /// Every action, with whether it is on. A text is not printed, only how long it is.
    List,
    /// All that one does, with its text and what its program is started with.
    Show {
        /// Its name.
        name: String,
    },
    /// Do one now. A text goes into the program in front, which is mostly this terminal: with `--after` there is time to
    /// go to another one. Ctrl C stops it.
    Run {
        /// Its name.
        name: String,
        /// Wait so many seconds first.
        #[arg(long, value_name = "SECONDS", default_value_t = 0, value_parser = clap::value_parser!(u8).range(0..=60))]
        after: u8,
    },
    /// Have the system ask you whether Device Center may type. It is needed once, for actions that type or press keys.
    Allow {
        /// Ask for the mouse instead: a Linux desktop on Wayland has another answer for it.
        #[arg(long)]
        mouse: bool,
    },
    /// Write them all to a file. It holds your texts, and the programs with what they are started with: read it before you
    /// give it to someone. An existing file is never written over.
    Export {
        /// The new file.
        file: PathBuf,
    },
    /// Show all that a file has, and with `--yes` take it. What is taken is off until you turn it on in the app, and
    /// nothing of yours is replaced.
    Import {
        /// The file.
        file: PathBuf,
        /// Take it.
        #[arg(long)]
        yes: bool,
    },
}

/// Runs the command.
pub(crate) fn run(cli: &Cli, command: &ActionCommand) -> Result<u8, Failure> {
    let dir = app::data_dir()?;
    let library = || actions::load(&dir).map_err(|e| failed(&e));
    match command {
        ActionCommand::List => list(&library()?, cli.json),
        ActionCommand::Show { name } => show(find(&library()?, name)?, cli.json),
        ActionCommand::Run { name, after } => do_one(cli, &dir, find(&library()?, name)?, *after),
        ActionCommand::Allow { mouse: false } => allow(&dir, Use::Keys),
        ActionCommand::Allow { mouse: true } => allow(&dir, Use::Pointer),
        ActionCommand::Export { file } => export(&library()?, file),
        ActionCommand::Import { file, yes } => import(&dir, file, *yes, &app_is_closed),
    }
}

fn failed(error: &StoreError) -> Failure {
    let code = match error {
        StoreError::Io(_) => 1,
        StoreError::File(_) => USAGE,
    };
    Failure::new(code, error.to_string())
}

fn find<'a>(library: &'a Library, name: &str) -> Result<&'a Action, Failure> {
    let missing = "There is no action of this name. `dcx action list` shows them.";
    library
        .get(name)
        .ok_or_else(|| Failure::new(USAGE, missing))
}

/// An action without what is private in it.
fn in_json(action: &Action) -> Value {
    let mut value = json!({
        "name": action.name,
        "on": action.on,
        "key": action.key.map(ActionKey::to_text),
    });
    let does = match &action.does {
        Does::Open(Open::Installed { id, name }) => {
            json!({ "does": "installed", "program": name.reveal(), "entry": id.reveal() })
        }
        Does::Open(Open::Program { program, args }) => {
            json!({ "does": "program", "program": program.reveal(), "arguments": args.len() })
        }
        Does::Open(Open::File(_)) => json!({ "does": "file" }),
        Does::Open(Open::Web(_)) => json!({ "does": "web" }),
        Does::Text(text) => json!({ "does": "text", "letters": text.letters() }),
        Does::Keys(keys) => {
            json!({ "does": "keys", "keys": keys.steps.len(), "times": keys.times })
        }
        Does::Scene(name) => json!({ "does": "scene", "scene": name }),
        Does::Mouse(_) => json!({ "does": "mouse", "what": action.does.summary() }),
    };
    if let (Some(value), Value::Object(does)) = (value.as_object_mut(), does) {
        value.extend(does);
    }
    value
}

fn list(library: &Library, as_json: bool) -> Result<u8, Failure> {
    if as_json {
        let all: Vec<Value> = library.actions.iter().map(in_json).collect();
        say(&json!({ "format": dc_api::json::FORMAT, "actions": all }).to_string())?;
        return Ok(0);
    }
    if library.actions.is_empty() {
        say("There are no actions yet. Make one in Device Center, under Settings, Actions.")?;
    }
    for action in &library.actions {
        let off = if action.on { "" } else { " (off)" };
        say(&format!("{}{off}", action.name))?;
        say(&format!("  {}", action.does.summary()))?;
        if let Some(key) = action.key {
            say(&format!("  A button has it, with the key {}", key.label()))?;
        }
    }
    Ok(0)
}

/// All that one does, with what to know of it. A file that has the right to run here is a program too, whatever it is called.
fn in_full(action: &Action) -> Vec<String> {
    let mut lines = action.does.in_full();
    if let Does::Open(Open::File(path)) = &action.does
        && !actions::is_a_program(path.reveal())
        && actions::may_run(path.reveal())
    {
        lines.push(actions::RUNS.to_owned());
    }
    lines.extend(action.does.about_enter().map(str::to_owned));
    lines
}

fn show(action: &Action, as_json: bool) -> Result<u8, Failure> {
    let lines = in_full(action);
    if as_json {
        let mut value = in_json(action);
        if let Some(value) = value.as_object_mut() {
            value.insert("in_full".to_owned(), json!(lines));
        }
        say(&json!({ "format": dc_api::json::FORMAT, "action": value }).to_string())?;
        return Ok(0);
    }
    say(&action.name)?;
    for line in lines {
        say(&format!("  {line}"))?;
    }
    Ok(0)
}

fn do_one(cli: &Cli, dir: &Path, action: &Action, after: u8) -> Result<u8, Failure> {
    if !action.on {
        return Err(Failure::new(
            1,
            "This action is off. Read what it does, then turn it on in Device Center.",
        ));
    }
    if crate::replayed(cli) {
        return Err(Failure::new(USAGE, "Nothing is done in a replay."));
    }
    if let Does::Scene(scene) = &action.does {
        std::thread::sleep(Duration::from_secs(after.into()));
        let command = SceneCommand::Use {
            name: scene.clone(),
            kind: Some(SceneKind::Scene),
        };
        return scene::run(cli, &command);
    }
    let interrupted = app::on_interrupt(Arc::new(app::Wake::default()))?;
    let ended = play(dir, &action.does, after, &interrupted)?;
    let (answer, hint) = told(cli.json, action, &ended);
    say(&answer)?;
    if let Some(hint) = hint {
        // Beside the answer, which can be JSON.
        writeln!(std::io::stderr().lock(), "{hint}")?;
    }
    Ok(u8::from(!ended.worked()))
}

/// What is said of how it ended: the answer, and what helps.
fn told(as_json: bool, action: &Action, ended: &Ended) -> (String, Option<&'static str>) {
    let (what, more) = ended.words(&action.does);
    let text = format!("{what} {more}").trim().to_owned();
    let answer = if as_json {
        let result = match ended {
            Ended::Opened => "started",
            Ended::Typed(_) => "typed",
            Ended::Stopped(_) => "stopped",
            Ended::NotOpened(_) | Ended::NotTyped(_) => "failed",
            Ended::Busy => "busy",
        };
        let format = dc_api::json::FORMAT;
        json!({ "format": format, "name": action.name, "result": result, "text": text }).to_string()
    } else {
        text
    };
    let not_allowed = *ended == Ended::NotTyped(actions::TypeError::NotAllowed);
    let hint = not_allowed.then_some(match action.does.uses() {
        Some(Use::Pointer) => "Allow it with: dcx action allow --mouse",
        Some(Use::Keys) | None => "Allow it with: dcx action allow",
    });
    (answer, hint)
}

fn play(dir: &Path, does: &Does, after: u8, stop: &AtomicBool) -> Result<Ended, Failure> {
    let repaint: dc_api::Repaint = Arc::new(|| {});
    let delay = Duration::from_secs(after.into());
    let playing = Playing::start(dir.to_path_buf(), does, delay, repaint);
    let mut playing = playing.ok_or_else(|| Failure::new(1, "This action cannot be done here."))?;
    let mut told = false;
    loop {
        if let Some(ended) = playing.poll() {
            return Ok(ended);
        }
        if stop.load(Ordering::Relaxed) {
            playing.stop();
        }
        if playing.now() == Now::LetGo && !told {
            // Beside the answer, which can be JSON.
            writeln!(
                std::io::stderr().lock(),
                "Let go of Shift, Ctrl, Alt and the Windows or Command key."
            )?;
            told = true;
        }
        std::thread::sleep(LOOK);
    }
}

fn allow(dir: &Path, of: Use) -> Result<u8, Failure> {
    if actions::leave(dir, of) == actions::Leave::Given {
        say(match of {
            Use::Keys => "Typing is allowed already.",
            Use::Pointer => "Using the mouse is allowed already.",
        })?;
        return Ok(0);
    }
    if cfg!(target_os = "macos") {
        say(
            "Allow Device Center in the window that opens: Privacy & Security, Accessibility. This terminal may need it too.",
        )?;
    } else {
        say(
            "Your desktop asks you in a window called Remote Desktop. Turn on Allow Remote Interaction, leave Remember This Selection on, and click Share.",
        )?;
    }
    match actions::ask(dir, of) {
        Ok(()) => {
            say("Allowed.")?;
            Ok(0)
        }
        Err(error) => Err(Failure::new(1, format!("Not allowed: {error}."))),
    }
}

fn export(library: &Library, file: &Path) -> Result<u8, Failure> {
    if library.actions.is_empty() {
        return Err(Failure::new(1, "There are no actions to export yet."));
    }
    actions::export(file, library).map_err(|e| match e {
        StoreError::Io(std::io::ErrorKind::AlreadyExists) => Failure::new(
            USAGE,
            "There is a file of this name already. It was left as it is.",
        ),
        StoreError::Io(_) | StoreError::File(_) => failed(&e),
    })?;
    say(
        "Exported. The file holds your texts, and the programs with what they are started with: read it before you give it to someone.",
    )?;
    Ok(0)
}

/// The app keeps the actions while it runs and would write its own over them.
fn app_is_closed() -> Result<(), Failure> {
    let repaint: dc_api::Repaint = Arc::new(|| {});
    if matches!(dc_api::control::Client::find(repaint), Ok(Some(_)) | Err(_)) {
        return Err(Failure::new(
            1,
            "Device Center is running. Import the file there, under Settings, Actions, or quit it first.",
        ));
    }
    Ok(())
}

/// `closed` checks that the app does not run.
fn import(
    dir: &Path,
    file: &Path,
    yes: bool,
    closed: &dyn Fn() -> Result<(), Failure>,
) -> Result<u8, Failure> {
    let incoming = actions::import(file).map_err(|e| failed(&e))?;
    for action in &incoming.actions {
        say(&action.name)?;
        for line in in_full(action) {
            say(&format!("    {line}"))?;
        }
    }
    if !yes {
        say(
            "Nothing was changed. An action can start any program and type anything, as if you did it. Add --yes to take these.",
        )?;
        return Ok(0);
    }
    closed()?;
    // Read only now: the app can have changed them since this command began.
    let mut library = actions::load(dir).map_err(|e| failed(&e))?;
    let taken = library
        .take_in(&incoming, &|_| true)
        .map_err(|e| Failure::new(USAGE, e.to_string()))?;
    actions::save(dir, &library).map_err(|e| failed(&e))?;
    say(&format!(
        "Imported {taken}. They are off: turn each one on in Device Center, under Settings, Actions."
    ))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program reads the answer: with `--json` it is one JSON value and nothing else.
    #[test]
    fn the_way_to_allow_typing_is_no_part_of_the_answer() {
        let action = Action {
            name: "Sign-off".to_owned(),
            does: Does::Text(actions::Private::new("hunter2".to_owned())),
            on: true,
            key: None,
            unread: false,
        };
        let ended = Ended::NotTyped(actions::TypeError::NotAllowed);
        let (answer, hint) = told(true, &action, &ended);
        let value: serde_json::Value = serde_json::from_str(&answer).unwrap();
        assert_eq!(value["result"], "failed");
        assert_eq!(hint, Some("Allow it with: dcx action allow"));
        assert!(!answer.contains("dcx") && !answer.contains("hunter2"));
        assert_eq!(
            told(false, &action, &Ended::Opened),
            ("Started.".to_owned(), None)
        );
    }

    fn library(name: &str) -> Library {
        let mut library = Library::default();
        let does = Does::Text(actions::Private::new("Hello".to_owned()));
        library.keep(None, name, does).unwrap();
        library
    }

    /// The app writes its list when it is closed, while this command looks whether it runs.
    #[test]
    fn what_the_app_saved_last_is_not_lost_by_an_import() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("others.json");
        actions::export(&file, &library("From a file")).unwrap();
        actions::save(dir.path(), &library("Old")).unwrap();
        let closed = || {
            actions::save(dir.path(), &library("Made just now")).unwrap();
            Ok(())
        };
        assert_eq!(import(dir.path(), &file, true, &closed).ok(), Some(0));
        let kept = actions::load(dir.path()).unwrap();
        let names: Vec<&str> = kept.actions.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Made just now", "From a file"]);
        // While it runs, nothing is written.
        let runs = || Err(Failure::new(1, "it runs"));
        assert!(import(dir.path(), &file, true, &runs).is_err());
        assert_eq!(actions::load(dir.path()).unwrap(), kept);
    }

    #[test]
    fn what_presses_enter_is_said_to() {
        let last = |keys: &str| {
            let text = format!(
                r#"{{"format":"device-center-actions","version":1,"actions":[{{"name":"A","does":{{"keys":{{"keys":[{{"key":"{keys}","wait_ms":0}}],"times":1}}}}}}]}}"#
            );
            let read = actions::parse(text.as_bytes(), actions::Kind::ForOthers).unwrap();
            in_full(&read.actions[0]).pop().unwrap()
        };
        assert!(last("enter").starts_with("It presses Enter."));
        assert!(last("ctrl+m").starts_with("It presses Ctrl + M or Ctrl + J,"));
        assert!(!last("ctrl+c").contains("terminal"));
    }
}
