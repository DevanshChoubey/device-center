//! `dcx scene …`: scenes, our own named sets of settings for one or more devices of any maker (`dc_api::scenes`). The
//! app and `dcx` keep them in one file. A scene is made in the app, from what the devices say.
//!
//! `list`, `export` and `import` touch no device. `use` sends the usual changes, each confirmed by its device, and says
//! which were not; it uses the running app for Bluetooth devices, as `dcx set` does.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use clap::{Subcommand, ValueEnum};
use dc_api::headsets::Headsets;
use dc_api::input_devices::InputDevices;
use dc_api::scenes::{
    self, By, Do, Effect, Group, Item, Library, Meant, Place, Reach, Run, Scene, State, StoreError,
};
use dc_api::{ApiError, Ticket, WriteOutcome};
use dc_core::DeviceId;
use serde_json::json;

use crate::app::{self, App, Wake};
use crate::args::Cli;
use crate::select::settled;
use crate::{Failure, NOT_CONFIRMED, SETTLE_LIMIT, USAGE, headset, input, say};

/// How often the answers of the devices on USB are looked at: their services wake nobody here.
const TICK: Duration = Duration::from_millis(50);

/// What to do with the scenes.
#[derive(Debug, Subcommand)]
pub(crate) enum SceneCommand {
    /// Every scene, set of keys, equalizer and game, with what it sets. The app puts the settings of a game on while it runs.
    List,
    /// Put one on: sends each change once and waits for its device to confirm it.
    Use {
        /// Its name.
        name: String,
        /// Which kind it is, when two kinds have the name.
        #[arg(long, value_enum)]
        kind: Option<SceneKind>,
    },
    /// Write them all to a file for another computer or person. It names models, and has no address, serial number or
    /// name of a device, of you or of this computer. An existing file is never written over.
    Export {
        /// The new file.
        file: PathBuf,
    },
    /// Show what is in such a file and what it would replace. With `--yes`, take it. Nothing is sent to a device.
    Import {
        /// The file.
        file: PathBuf,
        /// Take what is in it.
        #[arg(long)]
        yes: bool,
    },
}

/// The kinds of sets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub(crate) enum SceneKind {
    /// A scene.
    Scene,
    /// What keys do.
    Keys,
    /// An equalizer.
    Equalizer,
}

impl SceneKind {
    const fn group(self) -> Group {
        match self {
            Self::Scene => Group::Scenes,
            Self::Keys => Group::Keys,
            Self::Equalizer => Group::Equalizers,
        }
    }
}

const fn heading(group: Group) -> &'static str {
    match group {
        Group::Scenes => "Scenes",
        Group::Keys => "Keys",
        Group::Equalizers => "Equalizers",
        Group::Games => "Games",
    }
}

/// Runs the command.
pub(crate) fn run(cli: &Cli, command: &SceneCommand) -> Result<u8, Failure> {
    let dir = app::data_dir()?;
    let library = scenes::load(&dir).map_err(|e| failed(&e))?;
    match command {
        SceneCommand::List => list(&library, cli.json),
        SceneCommand::Use { name, kind } => put_on(cli, &library, name, *kind),
        SceneCommand::Export { file } => export(&library, file),
        SceneCommand::Import { file, yes } => import(&dir, library, file, *yes),
    }
}

fn failed(error: &StoreError) -> Failure {
    let code = match error {
        StoreError::Io(_) => 1,
        StoreError::File(_) => USAGE,
    };
    Failure::new(code, error.to_string())
}

fn list(library: &Library, as_json: bool) -> Result<u8, Failure> {
    if as_json {
        // The same words as in the file for others, which is the documented form of a scene.
        let text = library.to_text(scenes::Kind::ForOthers);
        let value: serde_json::Value = serde_json::from_str(&text).unwrap_or_default();
        say(&json!({ "format": dc_api::json::FORMAT, "library": value }).to_string())?;
        return Ok(0);
    }
    let mut any = false;
    for group in Group::ALL {
        let sets = library.group(group);
        if sets.is_empty() {
            continue;
        }
        any = true;
        say(heading(group))?;
        for set in sets {
            say(&format!("  {}", set.name))?;
            for line in scenes::lines(set) {
                say(&format!("    {line}"))?;
            }
            if group == Group::Games {
                let on = if set.by_program { "on" } else { "off" };
                say(&format!("    Change with this game: {on}"))?;
            }
        }
    }
    if !any {
        say(
            "There are no scenes yet. Make one in Device Center, from what your devices are set to.",
        )?;
    }
    Ok(0)
}

fn find<'a>(
    library: &'a Library,
    name: &str,
    kind: Option<SceneKind>,
) -> Result<&'a Scene, Failure> {
    // A game is put on by the app alone, which also puts the values from before back.
    let is_game = kind.is_none() && library.get(Group::Games, name).is_some();
    let groups = Group::ALL
        .into_iter()
        .filter(|g| *g != Group::Games)
        .filter(|g| kind.is_none_or(|k| k.group() == *g));
    let found: Vec<&Scene> = groups.filter_map(|g| library.get(g, name)).collect();
    match found.as_slice() {
        [one] => Ok(one),
        [] if is_game => Err(Failure::new(
            USAGE,
            "This is a game. Device Center puts its settings on while it runs, and the values from before back.",
        )),
        [] => Err(Failure::new(
            USAGE,
            "There is no scene of this name. `dcx scene list` shows them.",
        )),
        [..] => Err(Failure::new(
            USAGE,
            "More than one kind has this name. Say which with --kind.",
        )),
    }
}

/// The services a scene needs, and only those.
struct Services {
    app: Option<App>,
    headsets: Option<Headsets>,
    inputs: Option<InputDevices>,
}

impl Services {
    fn start(cli: &Cli, scene: &Scene) -> Result<Self, Failure> {
        let needs = |reach| scene.parts.iter().any(|p| p.reach == reach);
        // Replayed devices are Bluetooth ones, and nothing real is opened beside them.
        let usb = !crate::replayed(cli);
        let mut services = Self {
            app: None,
            headsets: None,
            inputs: None,
        };
        if needs(Reach::Bluetooth) {
            services.app = Some(App::start(cli, false)?);
        }
        if usb && needs(Reach::Headset) {
            let headsets = headset::start(cli)?;
            headsets
                .listed()
                .wait()
                .map_err(|e| Failure::new(1, e.to_string()))?;
            services.headsets = Some(headsets);
        }
        if usb && needs(Reach::Input) {
            let devices = input::start(cli)?;
            devices.keep_backups_in(&app::data_dir()?);
            devices.listed().wait().map_err(|e| input::failed(&e))?;
            services.inputs = Some(devices);
        }
        Ok(services)
    }

    fn places(&self) -> Vec<Place> {
        let devices = self.app.as_ref().map_or_else(Vec::new, App::devices);
        let headsets = self.headsets.as_ref().map(Headsets::snapshots);
        let inputs = self.inputs.as_ref().map(InputDevices::snapshots);
        let inputs = dc_api::input_devices::once_each(&inputs.unwrap_or_default());
        scenes::places(&devices, &headsets.unwrap_or_default(), &inputs)
    }

    /// Waits until the Bluetooth devices the scene means have said what they are set to.
    fn settle(&self, scene: &Scene) {
        let Some(app) = &self.app else { return };
        app.wait_for(SETTLE_LIMIT, |devices| {
            let places = scenes::places(devices, &[], &[]);
            scene
                .parts
                .iter()
                .all(|part| match scenes::meant(part, &places) {
                    Meant::One(place) => devices
                        .iter()
                        .find(|d| d.id == place.id)
                        .is_none_or(settled),
                    Meant::None | Meant::Several => true,
                })
        });
    }

    fn set(&self, id: DeviceId, item: &Item) -> Ticket<WriteOutcome> {
        let sent = match item {
            Item::Bluetooth(setting) => self.app.as_ref().map(|a| a.manager.set(&id, *setting)),
            Item::Headset(setting) => self.headsets.as_ref().map(|h| h.set(&id, *setting)),
            Item::Input(setting) => self.inputs.as_ref().map(|i| i.set(id, setting.clone())),
            Item::Key { position, does } => {
                let inputs = self.inputs.as_ref();
                inputs.map(|i| i.set_key(id, *position, *does))
            }
        };
        sent.unwrap_or_else(|| Ticket::refused(ApiError::DeviceUnknown))
    }

    fn read(&self, id: DeviceId) -> Ticket<()> {
        let sent = self.inputs.as_ref().map(|i| i.read_settings(id));
        sent.unwrap_or_else(|| Ticket::refused(ApiError::DeviceUnknown))
    }

    fn stop(self) {
        if let Some(app) = self.app {
            app.stop();
        }
    }
}

fn put_on(
    cli: &Cli,
    library: &Library,
    name: &str,
    kind: Option<SceneKind>,
) -> Result<u8, Failure> {
    let scene = find(library, name, kind)?;
    let services = Services::start(cli, scene)?;
    services.settle(scene);
    let run = carry_out(&services, scene);
    services.stop();
    say(&format!("{}: {}", run.name(), run.line()))?;
    for step in run.steps() {
        let how = match step.state {
            State::Set => "set",
            State::Waiting | State::Sent | State::Not(_) => "not set",
        };
        let value = scenes::value(&step.item);
        say(&format!(
            "  {}: {}: {value}: {how}",
            step.device, step.title
        ))?;
    }
    for failure in run.failures() {
        say(&failure)?;
    }
    Ok(if run.all_set() { 0 } else { NOT_CONFIRMED })
}

fn carry_out(services: &Services, scene: &Scene) -> Run {
    let wake = services
        .app
        .as_ref()
        .map_or_else(|| Arc::new(Wake::default()), |a| Arc::clone(&a.wake));
    let mut run = Run::new(scene, &services.places(), By::Hand);
    let mut sent: BTreeMap<DeviceId, Ticket<WriteOutcome>> = BTreeMap::new();
    let mut read: BTreeMap<DeviceId, Ticket<()>> = BTreeMap::new();
    loop {
        for step in run.due(&services.places(), &|_| false) {
            match step {
                Do::Read(id) => drop(read.insert(id, services.read(id))),
                Do::Set(id, item) => drop(sent.insert(id, services.set(id, &item))),
            }
        }
        if run.done() {
            return run;
        }
        sent.retain(|id, ticket| {
            ticket.poll().is_none_or(|answer| {
                run.answered(*id, &answer);
                false
            })
        });
        read.retain(|id, ticket| {
            ticket.poll().is_none_or(|answer| {
                run.was_read(*id, &answer);
                false
            })
        });
        if !sent.is_empty() || !read.is_empty() {
            wake.wait(TICK);
        }
    }
}

fn export(library: &Library, file: &Path) -> Result<u8, Failure> {
    if Group::ALL.iter().all(|g| library.group(*g).is_empty()) {
        return Err(Failure::new(1, "There are no scenes to export yet."));
    }
    scenes::export(file, library).map_err(|e| match e {
        StoreError::Io(std::io::ErrorKind::AlreadyExists) => Failure::new(
            USAGE,
            "There is a file of this name already. It was left as it is.",
        ),
        StoreError::Io(_) | StoreError::File(_) => failed(&e),
    })?;
    say("Exported.")?;
    let left = library.not_exported();
    if left > 0 {
        say(&format!(
            "Left out: the settings for {left} device(s) whose model Device Center does not know."
        ))?;
    }
    Ok(0)
}

fn import(dir: &Path, mut library: Library, file: &Path, yes: bool) -> Result<u8, Failure> {
    let incoming = scenes::import(file).map_err(|e| failed(&e))?;
    for set in library.compare(&incoming) {
        let effect = match set.effect {
            Effect::New => "new",
            Effect::Replaces => "replaces yours",
            Effect::Same => "the same as yours",
        };
        say(&format!("{} ({}): {effect}", set.name, one_of(set.group)))?;
        for line in set.lines {
            say(&format!("    {line}"))?;
        }
    }
    if !yes {
        say("Nothing was changed. Add --yes to take these; no device is changed by that either.")?;
        return Ok(0);
    }
    // The app keeps the scenes while it runs and would write its own over them.
    let repaint: dc_api::Repaint = Arc::new(|| {});
    if matches!(dc_api::control::Client::find(repaint), Ok(Some(_)) | Err(_)) {
        return Err(Failure::new(
            1,
            "Device Center is running. Import the file there, under Settings, Scenes, or quit it first.",
        ));
    }
    let taken = library
        .take_in(&incoming, &|_, _| true)
        .map_err(|e| Failure::new(USAGE, e.to_string()))?;
    scenes::save(dir, &library).map_err(|e| failed(&e))?;
    say(&format!("Imported {taken}. Nothing was sent to a device."))?;
    Ok(0)
}

const fn one_of(group: Group) -> &'static str {
    match group {
        Group::Scenes => "scene",
        Group::Keys => "keys",
        Group::Equalizers => "equalizer",
        Group::Games => "game",
    }
}
