//! `dcx`, the device-center command-line tool: list paired devices, show a device's state with
//! the freshness of every value, show the battery of every wireless device, change a setting and wait for the device to confirm it, watch
//! changes, connect or disconnect a device, record a device's frames as a fixture, scan for nearby devices and pair one (`dcx scan`,
//! `dcx pair`, which confirms on a terminal and never pairs without one), feed the desktop widgets
//! (`dcx waybar`, `dcx widget`), and do what the app's
//! global shortcuts do (`dcx shortcut`), and read and change the settings of mice and keyboards on USB
//! (`dcx input`), and put on, export and import scenes (`dcx scene`).
//!
//! It imports only `dc-api` and `dc-core` (rule C1). Exit codes: 0 done, 1 failed, 2 the
//! command or the device it names is wrong (no match, or more than one; `dcx pair` also uses it
//! when nothing was paired because the confirmation was declined, interrupted or impossible), 3 the device (or,
//! for `dcx connect`, `dcx disconnect` and `dcx shortcut`, the system or the sound system) did not
//! confirm a change. `dcx shortcut` exits 1 whenever it changed nothing.

mod action;
mod airpods_link;
mod app;
mod args;
mod args_airpods;
mod args_bose;
mod args_cambridge;
mod args_edifier;
mod args_galaxy;
mod args_gfps;
mod args_huawei;
mod args_huawei_gestures;
mod args_input;
mod args_jabra;
mod args_jbl;
mod args_nothing;
mod args_pixel;
mod args_sennheiser;
mod args_soundcore;
mod args_vivo;
mod args_xiaomi;
mod batteries;
mod buds_try;
mod check;
mod connect;
mod corsair_wake;
mod find;
mod follow;
mod headset;
mod headset_try;
mod input;
mod input_buttons;
mod input_colours;
mod input_keys;
mod input_macros;
mod input_more;
mod input_ready;
mod input_screen;
mod input_send;
mod input_try;
mod lights_all;
mod listed;
mod music;
mod oppo;
mod pair;
mod render;
mod render_airpods;
mod render_bose;
mod render_cambridge;
mod render_earbuds;
mod render_edifier;
mod render_galaxy;
mod render_gfps;
mod render_huawei;
mod render_input;
mod render_jabra;
mod render_jbl;
mod render_nothing;
mod render_oppo;
mod render_pixel;
mod render_sennheiser;
mod render_soundcore;
mod render_vivo;
mod render_xiaomi;
mod report;
mod scene;
mod select;
mod shortcut;
mod sound_preset;
mod soundfix;
mod two_devices;
mod update;
mod widget;

use std::fmt::Write as _;
use std::io::{self, Write as _};
use std::process::ExitCode;
use std::time::Duration;

use clap::Parser as _;
use dc_api::{
    ApiError, DeviceSnapshot, NcAsmSetting, Setting, Silence, SpeakToChatConfig, TouchFunctions,
    WriteOutcome, json,
};
use dc_core::{Freshness, LinkState, Reading, WriteState};

use crate::app::App;
use tracing_subscriber::filter::{LevelFilter, Targets};
use tracing_subscriber::layer::SubscriberExt as _;
use tracing_subscriber::util::SubscriberInitExt as _;
use tracing_subscriber::{Layer as _, fmt};

use crate::args::{Change, Cli, Command, LogLevel, UpdateCommand};

/// How long `status` and `set` wait for a device's readings to settle. Init can take 35 s when
/// the device does not answer (two requests asked three times, 5 s each, then 5 s for the rest).
const SETTLE_LIMIT: Duration = Duration::from_secs(40);
/// How long `list` waits for links that are being set up.
const LIST_LIMIT: Duration = Duration::from_secs(15);

/// Exit code: the device did not confirm a change.
const NOT_CONFIRMED: u8 = 3;
/// Exit code: the command or the device it names is wrong.
const USAGE: u8 = 2;

/// Why `dcx` stops early: what to print and the exit code.
#[derive(Debug)]
struct Failure {
    code: u8,
    message: String,
    /// The system's Bluetooth could not be asked, for this reason (`dcx check` reports it).
    bluetooth: Option<ApiError>,
}

impl Failure {
    fn new(code: u8, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
            bluetooth: None,
        }
    }

    fn of_bluetooth(message: String, why: &ApiError) -> Self {
        Self {
            bluetooth: Some(why.clone()),
            ..Self::new(1, message)
        }
    }
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Self::new(1, format!("Cannot write the output: {e}"))
    }
}

fn main() -> ExitCode {
    // On macOS the Bluetooth stack answers only on the main thread's run loop: the command runs on
    // another thread while this one runs it. That thread also has more stack than Windows gives this one,
    // which reading the arguments needs already.
    let work = || {
        let cli = Cli::parse();
        if let Some(level) = cli.log {
            install_log(level);
        }
        run(&cli)
    };
    let outcome = match dc_api::run_with_main_loop(work) {
        Ok(outcome) => outcome,
        Err(_panic) => Err(Failure::new(1, "dcx stopped on an internal error.")),
    };
    match outcome {
        Ok(code) => ExitCode::from(code),
        Err(failure) => {
            let _ = writeln!(io::stderr().lock(), "{}", failure.message);
            ExitCode::from(failure.code)
        }
    }
}

/// Sends `tracing` events of device-center's own crates to stderr. No third-party crate's events
/// reach it: bluer and zbus log object paths that hold addresses (D7).
fn install_log(level: LogLevel) {
    let layer = fmt::layer()
        .with_ansi(false)
        .with_writer(io::stderr)
        .with_filter(log_filter(level));
    tracing_subscriber::registry().with(layer).init();
}

/// The filter `--log` uses: only device-center's own targets, at `level`.
fn log_filter(level: LogLevel) -> Targets {
    let level = match level {
        LogLevel::Error => LevelFilter::ERROR,
        LogLevel::Warn => LevelFilter::WARN,
        LogLevel::Info => LevelFilter::INFO,
        LogLevel::Debug => LevelFilter::DEBUG,
    };
    dc_api::LOG_TARGETS
        .iter()
        .fold(Targets::new(), |t, target| t.with_target(*target, level))
}

fn run(cli: &Cli) -> Result<u8, Failure> {
    widget::end_with_input();
    // The widgets read another `dcx`'s output: no device manager of their own.
    if let Command::Waybar { plain } = &cli.command {
        return widget::waybar(*plain);
    }
    if let Command::Widget { after } = &cli.command {
        return widget::widget(after);
    }
    let record = matches!(cli.command, Command::Record { .. });
    needs_a_terminal(&cli.command)?;
    let find_start = find::start_of(&cli.command);
    let galaxy_start = find::galaxy::start_of(&cli.command);
    if cli.json && !has_json(&cli.command) {
        return Err(Failure::new(
            USAGE,
            "Only `dcx list`, `dcx status`, `dcx watch`, `dcx batteries`, `dcx input`, `dcx \
             scene list` and `dcx update check` can print JSON.",
        ));
    }
    if let Some(done) = without_bluetooth(cli) {
        return done;
    }
    let app = match App::start(cli, record) {
        Err(Failure {
            bluetooth: Some(why),
            ..
        }) if matches!(cli.command, Command::Check { .. }) => {
            return check::print(&dc_api::check::without_bluetooth(&why.to_string()));
        }
        app => app?,
    };
    let result = match &cli.command {
        Command::List => list(&app, cli.json),
        Command::Status { device } => status(&app, device, cli.json),
        Command::Set { .. } if let Some(device) = find_start => find::start(&app, device),
        Command::Set { .. } if let Some(device) = galaxy_start => find::galaxy::start(&app, device),
        Command::Set { device, change } => set(&app, device, change),
        Command::Try { device, command } => buds_try::run(&app, device, command.as_ref()),
        Command::Connect { device } => connect::change(&app, device, true),
        Command::Disconnect { device } => connect::change(&app, device, false),
        Command::AirpodsLink { device, value } => airpods_link::run(&app, device, *value),
        Command::Check { device } => check::check(&app, device),
        Command::Report(args) => check::run(&app, &args.device)
            .and_then(|checked| report::print(&checked, args, replayed(cli))),
        Command::SoundPreset { command } => {
            let copies = dc_api::sound_preset::Originals::in_data_dir(&app::data_dir()?);
            sound_preset::run(&app, copies, command)
        }
        Command::Watch { device } => follow::watch(&app, device, cli.json),
        Command::Scan { seconds, all } => pair::scan(&app, *seconds, *all),
        Command::Pair { device } => pair::pair(&app, device),
        Command::Shortcut { action } => shortcut(&app, cli, action.action()),
        // Done above, since they work without Bluetooth.
        Command::Batteries { .. }
        | Command::Headset { .. }
        | Command::Input { .. }
        | Command::Action { .. }
        | Command::Scene { .. }
        | Command::Update { .. } => Ok(0),
        Command::Waybar { plain } => return widget::waybar(*plain),
        Command::Widget { after } => return widget::widget(after),
        Command::Soundfix { command } => soundfix::run(command, replayed(cli)),
        Command::Music { command } => music(cli, *command),
        // Stops the manager itself, to take the frames flushed as the links close.
        Command::Record { device, out } => return follow::record(app, device, out),
    };
    app.stop();
    result
}

/// Runs a command that needs no Bluetooth and starts no device manager; `None` for any other.
fn without_bluetooth(cli: &Cli) -> Option<Result<u8, Failure>> {
    Some(match &cli.command {
        // The network only.
        Command::Update {
            command: UpdateCommand::Check,
        } => update::check(cli.json, replayed(cli)),
        Command::Headset { command } => headset::run(cli, command),
        Command::Input { command } => input::run(cli, command),
        Command::Action { command } => action::run(cli, command),
        Command::Scene { command } => scene::run(cli, command),
        Command::Batteries { watch, passive } => batteries(cli, *watch, *passive),
        // The sound system only.
        Command::Soundfix { command } => soundfix::run(command, replayed(cli)),
        Command::Music { command } => music(cli, *command),
        Command::List
        | Command::Status { .. }
        | Command::Set { .. }
        | Command::Try { .. }
        | Command::Connect { .. }
        | Command::Disconnect { .. }
        | Command::AirpodsLink { .. }
        | Command::Check { .. }
        | Command::Report(_)
        | Command::Watch { .. }
        | Command::Scan { .. }
        | Command::Pair { .. }
        | Command::Shortcut { .. }
        | Command::SoundPreset { .. }
        | Command::Record { .. }
        | Command::Waybar { .. }
        | Command::Widget { .. } => return check_on_usb(cli),
    })
}

/// `dcx check` and `dcx report` of a mouse or keyboard on USB; `None` for any other. It needs no Bluetooth, and is
/// checked while that is out of order.
fn check_on_usb(cli: &Cli) -> Option<Result<u8, Failure>> {
    if let Command::Check { device } = &cli.command {
        let checked = input::check(cli, device)?;
        return Some(checked.and_then(|report| check::print(&report)));
    }
    let Command::Report(args) = &cli.command else {
        return None;
    };
    let checked = input::check(cli, &args.device)?;
    Some(checked.and_then(|report| report::print(&report, args, replayed(cli))))
}

/// Refuses what a person must confirm when there is no terminal to ask on. Before anything starts: no scan, no
/// Bluetooth, nothing paired or sent (rule A4).
fn needs_a_terminal(command: &Command) -> Result<(), Failure> {
    let why = if matches!(command, Command::Pair { .. }) {
        pair::NEEDS_TERMINAL
    } else if find::galaxy::start_of(command).is_some() {
        find::galaxy::NEEDS_TERMINAL
    } else if find::start_of(command).is_some() {
        find::NEEDS_TERMINAL
    } else {
        return Ok(());
    };
    if pair::Terminal::is_tty(&pair::StdTerminal::default()) {
        Ok(())
    } else {
        Err(Failure::new(USAGE, why))
    }
}

fn has_json(command: &Command) -> bool {
    match command {
        Command::List
        | Command::Status { .. }
        | Command::Watch { .. }
        | Command::Batteries { .. }
        | Command::Input { .. }
        | Command::Scene {
            command: scene::SceneCommand::List,
        }
        | Command::Action {
            command:
                action::ActionCommand::List
                | action::ActionCommand::Show { .. }
                | action::ActionCommand::Run { .. },
        }
        | Command::Update { .. } => true,
        Command::Action { .. }
        | Command::Scene { .. }
        | Command::Set { .. }
        | Command::Try { .. }
        | Command::Connect { .. }
        | Command::Disconnect { .. }
        | Command::AirpodsLink { .. }
        | Command::Check { .. }
        | Command::Report(_)
        | Command::Scan { .. }
        | Command::Pair { .. }
        | Command::Shortcut { .. }
        | Command::Headset { .. }
        | Command::Soundfix { .. }
        | Command::SoundPreset { .. }
        | Command::Music { .. }
        | Command::Record { .. }
        | Command::Waybar { .. }
        | Command::Widget { .. } => false,
    }
}

/// The headsets with a USB dongle for `dcx batteries`; none on a system where they are not supported.
/// With `--passive` no dongle is opened before the app is known to run.
fn dongles(
    key: [u8; 32],
    passive: bool,
    wake: &std::sync::Arc<app::Wake>,
) -> Option<batteries::Dongles> {
    use dc_api::headsets::Headsets;
    let woken = std::sync::Arc::clone(wake);
    let repaint: dc_api::Repaint = std::sync::Arc::new(move || woken.notify());
    let headsets = Headsets::start_monitor(
        key,
        app::data_dir().ok().as_deref(),
        dc_core::Clock::system(),
        repaint,
        passive,
    )
    .ok()?;
    Some(batteries::Dongles::new(headsets, !passive))
}

/// The mice and keyboards on USB for `dcx batteries`, as [`dongles`].
fn inputs(
    key: [u8; 32],
    passive: bool,
    wake: &std::sync::Arc<app::Wake>,
) -> Option<batteries::Inputs> {
    use dc_api::input_devices::InputDevices;
    let woken = std::sync::Arc::clone(wake);
    let repaint: dc_api::Repaint = std::sync::Arc::new(move || woken.notify());
    let start = if passive {
        InputDevices::start_passive
    } else {
        InputDevices::start
    };
    let dir = app::data_dir().ok();
    let devices = start(key, dir.as_deref(), dc_core::Clock::system(), repaint).ok()?;
    Some(batteries::Inputs::new(devices, !passive))
}

/// `dcx batteries`: our devices and this system's, never this system's beside replayed ones.
fn batteries(cli: &Cli, watch: bool, passive: bool) -> Result<u8, Failure> {
    let wake = std::sync::Arc::new(app::Wake::default());
    let replayed = replayed(cli);
    let (system, headsets, inputs) = if replayed {
        (dc_api::peripherals::SystemBatteries::none(), None, None)
    } else {
        let key = dc_api::load_or_create_id_key(&app::data_dir()?)
            .map_err(|e| Failure::new(1, e.to_string()))?;
        let woken = std::sync::Arc::clone(&wake);
        let system = dc_api::peripherals::SystemBatteries::start(
            key,
            dc_core::Clock::system(),
            std::sync::Arc::new(move || woken.notify()),
        );
        let usb = inputs(key, passive, &wake);
        (system, dongles(key, passive, &wake), usb)
    };
    let sources = batteries::Sources {
        own: if passive {
            batteries::Own::Passive(app::passive(cli, &wake)?)
        } else {
            batteries::Own::App(App::start_with(cli, false, std::sync::Arc::clone(&wake)))
        },
        system,
        headsets,
        inputs,
        replayed,
        wake,
    };
    let result = batteries::run(&sources, watch, cli.json);
    if let batteries::Own::App(Ok(app)) = sources.own {
        app.stop();
    }
    result
}

/// `dcx shortcut`: on this computer's sound system, never on a replay's.
fn shortcut(
    app: &App,
    cli: &Cli,
    action: dc_api::desktop::shortcuts::Action,
) -> Result<u8, Failure> {
    let mut sound = if replayed(cli) {
        shortcut::Sound::none()
    } else {
        let key = dc_api::load_or_create_id_key(&app::data_dir()?)
            .map_err(|e| Failure::new(1, e.to_string()))?;
        shortcut::Sound::of_this_system(key)
    };
    for line in shortcut::press(app, action, &mut sound)? {
        say(&line)?;
    }
    Ok(0)
}

/// `dcx music`, over this computer's sound system.
fn music(cli: &Cli, command: music::MusicCommand) -> Result<u8, Failure> {
    let mics = if replayed(cli) {
        None
    } else {
        let key = dc_api::load_or_create_id_key(&app::data_dir()?)
            .map_err(|e| Failure::new(1, e.to_string()))?;
        dc_api::desktop::mic::for_one_command(dc_api::desktop::mic_ids(key))
    };
    music::run(command, mics)
}

/// Whether the devices are replayed, or (tests) this computer's sound system is kept out of reach.
#[cfg(feature = "replay")]
fn replayed(cli: &Cli) -> bool {
    !cli.replay.is_empty() || std::env::var_os(shortcut::NO_SYSTEM_SOUND_ENV).is_some()
}

#[cfg(not(feature = "replay"))]
fn replayed(_cli: &Cli) -> bool {
    false
}

/// Writes one line to stdout.
fn say(line: &str) -> Result<(), Failure> {
    writeln!(io::stdout().lock(), "{line}")?;
    Ok(())
}

fn setting_up(l: LinkState) -> bool {
    match l {
        LinkState::Connecting | LinkState::Reconnecting { .. } => true,
        LinkState::Connected { .. } | LinkState::Lost { .. } | LinkState::NotConnected { .. } => {
            false
        }
    }
}

fn list(app: &App, json: bool) -> Result<u8, Failure> {
    let (devices, _) = app.wait_for(LIST_LIMIT, |d| d.iter().all(|s| !setting_up(s.link)));
    app.still_there()?;
    if json {
        say(&json::devices(&devices))?;
        return Ok(0);
    }
    if devices.is_empty() {
        say("No paired Bluetooth devices.")?;
    }
    for s in &devices {
        say(&render::list_line(s))?;
    }
    Ok(0)
}

/// The one device `query` names.
fn find(app: &App, query: &str) -> Result<DeviceSnapshot, Failure> {
    app.still_there()?;
    let devices = app.devices();
    let found = select::matching(&devices, query);
    match found.as_slice() {
        [one] => Ok((*one).clone()),
        [] => Err(Failure::new(
            USAGE,
            format!(
                "No paired device matches \"{query}\". Give its exact name or at least {} \
                 characters of its id; `dcx list` shows both.",
                select::MIN_PREFIX
            ),
        )),
        many => {
            let mut message = format!("\"{query}\" matches {} devices:", many.len());
            for s in many {
                let _ = write!(message, "\n  {}  {}", s.id.short(), render::device(s));
            }
            message.push_str("\nGive the id instead (at least 4 characters of it).");
            Err(Failure::new(USAGE, message))
        }
    }
}

/// The device once its readings have settled (or after [`SETTLE_LIMIT`], saying so).
fn settle(app: &App, query: &str) -> Result<DeviceSnapshot, Failure> {
    let id = find(app, query)?.id;
    let (devices, settled) = app.wait_for(SETTLE_LIMIT, |d| {
        d.iter()
            .find(|s| s.id == id)
            .is_none_or(|s| select::settled(s) && select::settings_settled(s))
    });
    app.still_there()?;
    let s = devices
        .into_iter()
        .find(|s| s.id == id)
        .ok_or_else(|| Failure::new(1, "The device is no longer paired; check `dcx list`."))?;
    if !settled {
        let _ = writeln!(
            io::stderr().lock(),
            "{} has not answered every request after {} s; showing what is known.",
            render::device(&s),
            SETTLE_LIMIT.as_secs()
        );
    }
    Ok(s)
}

fn status(app: &App, query: &str, json: bool) -> Result<u8, Failure> {
    let s = settle(app, query)?;
    if json {
        say(&json::device(&s))?;
    } else {
        say(&render::header(&s))?;
    }
    if select::busy(&s) {
        return Err(Failure::new(1, render::busy(&s)));
    }
    if select::refused(&s) {
        return Err(Failure::new(1, render::refused(&s)));
    }
    if json {
        return Ok(0);
    }
    for (label, text) in render::status_lines(&s) {
        say(&render::value_line(&label, &text))?;
    }
    // While it is connected: nothing can be changed otherwise.
    if matches!(s.link, LinkState::Connected { .. })
        && let Some(text) = s.settings_not_tried()
    {
        say(&text)?;
    }
    Ok(0)
}

fn set(app: &App, query: &str, change: &Change) -> Result<u8, Failure> {
    let s = settle(app, query)?;
    if select::busy(&s) {
        return Err(Failure::new(1, render::busy(&s)));
    }
    let setting = setting(&s, change)?;
    if !two_devices::may_send(&s, setting)? {
        return Ok(USAGE);
    }
    let ticket = app.manager.set(&s.id, setting);
    if let Some(Err(e)) = ticket.poll() {
        return Err(Failure::new(1, api_error(&s, &e)));
    }
    // What the device never says back is sent once: there is nothing to wait for.
    if let Setting::Airpods(dc_api::airpods::AirpodsSetting::Send(what)) = setting {
        ticket
            .wait()
            .map_err(|e| Failure::new(1, api_error(&s, &e)))?;
        say(&render_airpods::sent(what))?;
        return Ok(0);
    }
    if let Setting::Earbuds(dc_api::earbuds::EarbudsSetting {
        what: dc_api::earbuds::What::Curve,
        ..
    }) = setting
        && cannot_say_its_curve(&s)
    {
        ticket
            .wait()
            .map_err(|e| Failure::new(1, api_error(&s, &e)))?;
        say("Sent. The earbuds can't confirm it.")?;
        return Ok(0);
    }
    let answer = wait_for_write(app, &s, &ticket)?;
    match answer {
        Ok(WriteOutcome::Confirmed) => {
            say("Confirmed")?;
            if let Some(note) = xiaomi_strength_note(&s, setting) {
                say(&note)?;
            }
            if let Some(note) = dc_api::huawei::strength_note_after(&s, setting) {
                say(note)?;
            }
            Ok(0)
        }
        Ok(WriteOutcome::NotStored | WriteOutcome::NotConfirmed) => {
            let now = app.device(s.id).unwrap_or(s);
            // Edifier's timer may read back as the time left: what was read is said, not that the change failed.
            let timer = now
                .edifier
                .as_ref()
                .and_then(|e| render_edifier::timer_not_confirmed(e, setting));
            say(&timer.unwrap_or_else(|| not_confirmed(&now, setting)))?;
            if let Some(note) = dc_api::huawei::strength_note_after(&now, setting) {
                say(note)?;
            }
            if let Some(note) = dc_api::huawei::worn_only_note(&now) {
                say(note)?;
            }
            Ok(NOT_CONFIRMED)
        }
        Err(e) => Err(Failure::new(1, api_error(&s, &e))),
    }
}

/// Whether the equalizer of `s` is sent and never read back.
fn cannot_say_its_curve(s: &DeviceSnapshot) -> bool {
    let own = s.earbuds.as_ref().and_then(|e| e.curve.as_ref());
    own.is_some_and(|own| own.reading.is_none())
}

/// What is known of the strength of noise cancelling on Xiaomi earbuds: their word is no proof of the sound.
fn xiaomi_strength_note(s: &DeviceSnapshot, setting: Setting) -> Option<String> {
    use dc_api::xiaomi::NoiseLevel;
    let Setting::Xiaomi(dc_api::xiaomi::XiaomiSetting::Strength(level)) = setting else {
        return None;
    };
    if matches!(
        level,
        NoiseLevel::Regular | NoiseLevel::Voices | NoiseLevel::Surroundings
    ) {
        return Some(
            "The earbuds reported the transparency type. Check that the sound changed.".to_owned(),
        );
    }
    dc_api::xiaomi::model_of(s).and_then(dc_api::xiaomi::strength_note)
}

/// Waits for the answer to a write. "Waiting for ... to confirm" is printed only once a write is
/// in flight: the device shows it pending, or it answered `Confirmed` or `NotConfirmed` (which only
/// happens after a SET went out). A refusal made before anything was sent prints nothing.
fn wait_for_write(
    app: &App,
    s: &DeviceSnapshot,
    ticket: &dc_api::Ticket<WriteOutcome>,
) -> Result<Result<WriteOutcome, ApiError>, Failure> {
    let mut said = false;
    loop {
        let answer = ticket.poll();
        let in_flight = match &answer {
            Some(Ok(_)) => true,
            Some(Err(_)) => false,
            None => app.device(s.id).is_some_and(|d| select::write_pending(&d)),
        };
        if in_flight && !said {
            said = true;
            say(&format!("Waiting for {} to confirm…", render::name(s)))?;
        }
        if let Some(answer) = answer {
            return Ok(answer);
        }
        app.wake.wait(Duration::from_millis(50));
    }
}

/// The setting to send. A level or voice setting not given is the device's confirmed one,
/// never a default.
fn setting(s: &DeviceSnapshot, change: &Change) -> Result<Setting, Failure> {
    match change {
        Change::Mode { mode, level, voice } => {
            let current = current_listening(s);
            let ambient_level = level.or(current.map(|c| c.ambient_level));
            let focus_on_voice = voice
                .map(args::OnOff::is_on)
                .or(current.map(|c| c.focus_on_voice));
            match (ambient_level, focus_on_voice) {
                (Some(ambient_level), Some(focus_on_voice)) => {
                    Ok(Setting::Listening(NcAsmSetting {
                        mode: mode.mode(),
                        focus_on_voice,
                        ambient_level,
                    }))
                }
                (None, _) | (_, None) => Err(Failure::new(
                    1,
                    format!(
                        "The current noise control of {} is not known ({}), so the level and \
                         voice setting cannot be kept. Give both --level and --voice, or try again \
                         once `dcx status` shows it.",
                        render::device(s),
                        reason(&s.listening, s.silence)
                    ),
                )),
            }
        }
        Change::Eq { preset } => Ok(Setting::EqPreset(preset.preset())),
        Change::SpeakToChat { state } => Ok(Setting::SpeakToChat(state.is_on())),
        Change::SpeakToChatConfig {
            sensitivity,
            duration,
        } => speak_to_chat_config(s, *sensitivity, *duration),
        Change::Dsee { state } => Ok(Setting::Dsee(state.is_on())),
        Change::PauseWhenTakenOff { state } => Ok(Setting::PauseWhenTakenOff(state.is_on())),
        Change::AutoPowerOff { when } => Ok(Setting::AutoPowerOff(when.setting())),
        Change::VoiceNotifications { state } => Ok(Setting::VoiceNotifications(state.is_on())),
        Change::TouchSensor { left, right } => touch_setting(s, *left, *right),
        Change::NoiseControlCycle { cycle } => Ok(Setting::NcCycle(cycle.cycle())),
        Change::Listed { setting, value } => listed::change(*setting, value),
        Change::Galaxy(change) => change.setting(s),
        Change::Pixel { change } => change.setting(),
        Change::Nothing { change } => change.setting(s),
        Change::Soundcore { change } => change.setting().map_err(|e| Failure::new(USAGE, e)),
        Change::Bose(change) => change.setting(),
        Change::FastPair { change } => change.setting(),
        Change::Oppo { change } => change.setting().map_err(|e| Failure::new(USAGE, e)),
        Change::Cambridge { change } => Ok(change.setting()),
        Change::Xiaomi { change } => Ok(change.setting(s)),
        Change::Sennheiser { change } => {
            let picks = s.sennheiser.iter().flat_map(|h| h.picks.keys().copied());
            change.setting(&picks.collect::<Vec<_>>())
        }
        Change::Airpods { change } => Ok(change.setting()),
        Change::Edifier { change } => Ok(change.setting()),
        Change::Vivo { change } => Ok(change.setting()),
        Change::Earbuds { setting, value } => dc_api::earbuds::named_change(setting, value)
            .map(Setting::Earbuds)
            .map_err(|e| Failure::new(USAGE, e)),
        Change::Jbl { change } => Ok(change.setting()),
        Change::Huawei { change } => Ok(change.setting()),
        Change::Jabra { change } => jabra_setting(s, change),
        Change::EqBands { bands } => <[i8; 6]>::try_from(bands.as_slice())
            .map(Setting::EqBands)
            .map_err(|_| Failure::new(USAGE, "eq-bands takes exactly six values")),
        Change::EqTenBands { bands } => <[i8; 10]>::try_from(bands.as_slice())
            .map(Setting::TenBandEqBands)
            .map_err(|_| Failure::new(USAGE, "eq-ten-bands takes exactly ten values")),
        Change::EqTenPreset { preset } => Ok(Setting::TenBandEqPreset(preset.preset())),
    }
}

/// A Jabra change: what is not given is as the device has it now, and only its own settings are taken.
fn jabra_setting(s: &DeviceSnapshot, change: &args_jabra::JabraChange) -> Result<Setting, Failure> {
    let now = s.jabra.as_ref().and_then(|j| {
        Some(args_jabra::Now {
            gains: j.gains(confirmed_now(&j.equalizer)?),
            limits: j.gain_limits(),
        })
    });
    let extras = s.jabra.iter().flat_map(|j| j.extras.keys().copied());
    change.setting(now, &extras.collect::<Vec<_>>())
}

/// The value of a setting the device reported on this link (live or read), never one carried
/// over from an earlier link.
/// A speak-to-chat configuration: a part not given keeps the device's current one, which must be
/// from this connection.
fn speak_to_chat_config(
    s: &DeviceSnapshot,
    sensitivity: Option<args::SensitivityArg>,
    duration: Option<args::DurationArg>,
) -> Result<Setting, Failure> {
    let current = confirmed_now(&s.speak_to_chat_config);
    let sensitivity = sensitivity
        .map(args::SensitivityArg::sensitivity)
        .or(current.map(|c| c.sensitivity));
    let timeout = duration
        .map(args::DurationArg::timeout)
        .or(current.map(|c| c.timeout));
    match (sensitivity, timeout) {
        (Some(sensitivity), Some(timeout)) => Ok(Setting::SpeakToChatConfig(SpeakToChatConfig {
            sensitivity,
            timeout,
        })),
        (None, _) | (_, None) => Err(Failure::new(
            1,
            format!(
                "The current speak-to-chat configuration of {} is not known ({}), so the \
                 part you did not give cannot be kept. Give both --sensitivity and \
                 --duration, or try again once `dcx status` shows it.",
                render::device(s),
                reason(&s.speak_to_chat_config, s.silence)
            ),
        )),
    }
}

/// Both earbuds' touch functions: a side not given keeps the device's current one, which must be
/// from this connection.
fn touch_setting(
    s: &DeviceSnapshot,
    left: Option<args::TouchArg>,
    right: Option<args::TouchArg>,
) -> Result<Setting, Failure> {
    let current = confirmed_now(&s.touch_functions);
    let left = left
        .map(args::TouchArg::function)
        .or(current.map(|c| c.left));
    let right = right
        .map(args::TouchArg::function)
        .or(current.map(|c| c.right));
    match (left, right) {
        (Some(left), Some(right)) => Ok(Setting::TouchFunctions(TouchFunctions { left, right })),
        (None, _) | (_, None) => Err(Failure::new(
            1,
            format!(
                "The current touch sensor functions of {} are not known ({}), so the side \
                 you did not give cannot be kept. Give both --left and --right, or try \
                 again once `dcx status` shows them.",
                render::device(s),
                reason(&s.touch_functions, s.silence)
            ),
        )),
    }
}

fn confirmed_now<T: Copy>(r: &Reading<WriteState<T>>) -> Option<T> {
    match r {
        Reading::Value { value, freshness } => match freshness {
            Freshness::Live { .. } | Freshness::Snapshot { .. } => Some(*value.shown()),
            Freshness::Stale { .. } => None,
        },
        Reading::Unsupported { .. } | Reading::Error(_) => None,
    }
}

fn current_listening(s: &DeviceSnapshot) -> Option<NcAsmSetting> {
    confirmed_now(&s.listening)
}

fn reason<T>(r: &Reading<T>, silence: Silence) -> String {
    match r {
        Reading::Value { freshness, .. } => match freshness {
            // A device that stopped answering keeps its link: the value is from this connection.
            Freshness::Stale { since } if matches!(silence, Silence::Silent { .. }) => format!(
                "the last value was heard at {} on this connection, and the device has not \
                 answered since",
                render::clock_time(*since)
            ),
            Freshness::Stale { .. } => "the last value is from an earlier connection".to_owned(),
            Freshness::Live { .. } | Freshness::Snapshot { .. } => "it has a value".to_owned(),
        },
        Reading::Unsupported { reason } => reason.clone(),
        Reading::Error(e) => e.to_string(),
    }
}

/// The last confirmed value of a reading as `show` words it, with its freshness, or why the
/// reading has none.
fn confirmed<T>(
    r: &Reading<WriteState<T>>,
    show: impl Fn(&T) -> String,
) -> Result<(String, Freshness), String> {
    match r {
        Reading::Value { value, freshness } => Ok((show(value.shown()), *freshness)),
        Reading::Unsupported { reason } => Err(reason.clone()),
        Reading::Error(e) => Err(e.to_string()),
    }
}

/// What `show` says of the readings only `brand` has, or that the device has none.
fn of_brand<R>(
    readings: Option<&R>,
    brand: &str,
    show: impl FnOnce(&R) -> Result<(String, Freshness), String>,
) -> Result<(String, Freshness), String> {
    readings.map_or_else(|| Err(format!("the device has no {brand} readings")), show)
}

/// The confirmed value of a setting that the device itself lists.
fn confirmed_listed(
    s: &DeviceSnapshot,
    setting: dc_api::Listed,
) -> Result<(String, Freshness), String> {
    match s.listed.get(&setting) {
        Some(reading) => confirmed(reading, |v| listed::word(setting, *v)),
        None => Err("the device does not list this setting".to_owned()),
    }
}

/// "Not confirmed: still on `value` (`freshness`)", the value being the one the device last
/// confirmed.
fn not_confirmed(s: &DeviceSnapshot, setting: Setting) -> String {
    let shown = match setting {
        Setting::Listening(_) => confirmed(&s.listening, |v| render::listening(*v)),
        Setting::EqPreset(_) | Setting::EqBands(_) => {
            confirmed(&s.equalizer, |v| render::equalizer(*v))
        }
        Setting::TenBandEqBands(_) | Setting::TenBandEqPreset(_) => match &s.ten_band_equalizer {
            Some(reading) => confirmed(reading, |v| render::ten_band_equalizer(*v)),
            None => Err("the device has no ten-band equalizer".to_owned()),
        },
        Setting::SpeakToChat(_) => confirmed(&s.speak_to_chat, |v| render::switch(*v)),
        Setting::SpeakToChatConfig(_) => confirmed(&s.speak_to_chat_config, |v| {
            render::speak_to_chat_config(*v)
        }),
        Setting::Dsee(_) => confirmed(&s.dsee, |v| render::switch(*v)),
        Setting::PauseWhenTakenOff(_) => confirmed(&s.pause_when_taken_off, |v| render::switch(*v)),
        Setting::AutoPowerOff(_) => confirmed(&s.auto_power_off, |v| render::auto_power_off(*v)),
        Setting::VoiceNotifications(_) => confirmed(&s.voice_notifications, |v| render::switch(*v)),
        Setting::TouchFunctions(_) => {
            confirmed(&s.touch_functions, |v| render::touch_functions(*v))
        }
        Setting::NcCycle(_) => confirmed(&s.nc_cycle, |v| render::nc_cycle(*v)),
        Setting::Listed(setting, _) => confirmed_listed(s, setting),
        Setting::Galaxy(galaxy) => of_brand(s.galaxy.as_ref(), "Galaxy Buds", |r| {
            render_galaxy::confirmed_value(r, galaxy)
        }),
        Setting::Pixel(pixel) => of_brand(s.pixel.as_ref(), "Pixel Buds", |r| {
            render_pixel::confirmed_value(r, pixel)
        }),
        Setting::Gfps(gfps) => of_brand(s.gfps.as_ref(), "Fast Pair", |r| {
            render_gfps::confirmed_value(r, gfps)
        }),
        Setting::Bose(bose) => of_brand(s.bose.as_ref(), "Bose", |r| {
            render_bose::confirmed_value(r, bose)
        }),
        Setting::Nothing(nothing) => of_brand(s.nothing.as_ref(), "Nothing", |r| {
            render_nothing::confirmed_value(r, nothing)
        }),
        Setting::Soundcore(soundcore) => of_brand(s.soundcore.as_ref(), "Soundcore", |r| {
            render_soundcore::confirmed_value(r, soundcore)
        }),
        Setting::Oppo(oppo) => of_brand(s.oppo.as_ref(), "OPPO", |r| {
            render_oppo::confirmed_value(r, oppo)
        }),
        Setting::Cambridge(cambridge) => of_brand(s.cambridge.as_ref(), "Cambridge Audio", |r| {
            render_cambridge::confirmed_value(r, cambridge)
        }),
        Setting::Xiaomi(xiaomi) => of_brand(s.xiaomi.as_ref(), "Xiaomi", |r| {
            render_xiaomi::confirmed_value(r, xiaomi)
        }),
        Setting::Sennheiser(sennheiser) => of_brand(s.sennheiser.as_ref(), "Sennheiser", |r| {
            render_sennheiser::confirmed_value(r, sennheiser)
        }),
        Setting::Airpods(airpods) => of_brand(s.airpods.as_ref(), "AirPods", |r| {
            render_airpods::confirmed_value(r, airpods)
        }),
        Setting::Edifier(edifier) => of_brand(s.edifier.as_ref(), "Edifier", |r| {
            render_edifier::confirmed_value(r, edifier)
        }),
        Setting::Vivo(vivo) => of_brand(s.vivo.as_ref(), "vivo", |r| {
            render_vivo::confirmed_value(r, vivo)
        }),
        Setting::Earbuds(earbuds) => of_brand(s.earbuds.as_ref(), "`earbuds`", |r| {
            render_earbuds::confirmed_value(r, earbuds)
        }),
        Setting::Jbl(jbl) => of_brand(s.jbl.as_ref(), "JBL", |r| {
            render_jbl::confirmed_value(r, jbl)
        }),
        Setting::Huawei(huawei) => of_brand(s.huawei.as_ref(), "Huawei", |r| {
            render_huawei::confirmed_value(r, huawei)
        }),
        Setting::Jabra(jabra) => of_brand(s.jabra.as_ref(), "Jabra", |r| {
            render_jabra::confirmed_value(r, jabra)
        }),
    };
    match shown {
        Ok((value, f)) => format!("Not confirmed: still on {value} ({})", render::freshness(f)),
        Err(why) => format!("Not confirmed; the current value is not known ({why})"),
    }
}

/// A refusal from the device API, naming the device and what to do (rule B3).
fn api_error(s: &DeviceSnapshot, e: &ApiError) -> String {
    let device = render::device(s);
    match e {
        ApiError::DeviceUnknown => format!("{device} is no longer paired; check `dcx list`."),
        ApiError::NotConnected => format!("{device} is not connected. Connect it and try again."),
        ApiError::FeatureNotOnModel { feature, model } => {
            format!("{} is not available on {model}.", capitalised(feature))
        }
        ApiError::WritePending => format!(
            "An earlier change to {device} is still waiting for the device to confirm it. Wait \
             for it to finish and try again."
        ),
        ApiError::InvalidValue { what } => format!("The {what} is not a value {device} accepts."),
        ApiError::Refused { reason } => format!("{device} was not changed: {reason}."),
        ApiError::TimerNotOurs { .. } => format!("{device} was not changed: {e}."),
        ApiError::ChangedMore { .. } | ApiError::SentInPart => {
            format!("{}.", capitalised(&e.to_string()))
        }
        ApiError::ControlChannelBusy => render::busy(s),
        ApiError::HeldBySystem => format!(
            "The computer's own Bluetooth service is using the control channel of {device}. Turn \
             off BlueZ's experimental features (`Experimental` in /etc/bluetooth/main.conf), \
             restart Bluetooth and try again."
        ),
        ApiError::ConnectionRefused => render::refused(s),
        ApiError::Transport(text) => format!("Bluetooth error with {device}: {text}"),
        ApiError::StateUnknown { feature } => {
            format!("{device} has not reported its current {feature} yet. Try again in a moment.")
        }
        ApiError::TooManyRequests => format!(
            "Too many requests are waiting for {device}. Wait for them to finish and try again."
        ),
        ApiError::NotSupported { reason } => {
            format!("device-center cannot change {device}: {reason}.")
        }
        ApiError::ConnectFailed => format!(
            "Could not connect to {device}. It may be switched off, out of range or busy with \
             another device. device-center cannot tell which."
        ),
        ApiError::BluetoothOff => {
            format!(
                "Bluetooth is off, so {device} was not changed. Turn Bluetooth on and try again."
            )
        }
        ApiError::NoBluetoothAdapter => {
            format!("No Bluetooth adapter was found on this computer, so {device} was not changed.")
        }
        ApiError::BluetoothServiceGone => dc_api::SERVICE_GONE.to_owned(),
        // A command is retried by running it again (coordinator ruling after #162).
        ApiError::PermissionDenied => format!(
            "{device} was not changed: device-center is not allowed to use Bluetooth; allow it in \
             the system's privacy settings, then run the command again."
        ),
        ApiError::LinkNotConfirmed { connected } => format!(
            "The system did not report {device} {} in time. Check `dcx list`.",
            if *connected {
                "connected"
            } else {
                "disconnected"
            }
        ),
        ApiError::IdKey(_)
        | ApiError::Startup(_)
        | ApiError::CorsairCoolingDown { .. }
        | ApiError::CorsairWakeUnavailable
        | ApiError::Shutdown => e.to_string(),
    }
}

/// `text` with its first character in upper case (a feature name starts a sentence), unless its first word is a name
/// with its own spelling ("macOS", "dcx").
fn capitalised(text: &str) -> String {
    let word = text.split_whitespace().next().unwrap_or_default();
    let mut chars = text.chars();
    match chars.next() {
        Some(_) if word == "dcx" || word.chars().skip(1).any(char::is_uppercase) => text.to_owned(),
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use dc_api::ListeningMode;
    use dc_core::{DeviceClass, DeviceId, Timestamp, WriteState};

    use super::*;
    use crate::args::{ModeArg, OnOff};

    #[test]
    fn a_name_with_its_own_spelling_keeps_it_at_the_start() {
        assert_eq!(capitalised("macOS needs it"), "macOS needs it");
        assert_eq!(capitalised("dcx does it"), "dcx does it");
        assert_eq!(capitalised("the mouse sleeps"), "The mouse sleeps");
        assert_eq!(capitalised(""), "");
    }

    fn with_listening(freshness: Freshness) -> DeviceSnapshot {
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            Some("Studio Cans".to_owned()),
            Some("WH-1000XM4"),
            Some(DeviceClass::Headphones),
        );
        s.listening = Reading::Value {
            value: WriteState::Confirmed(NcAsmSetting {
                mode: ListeningMode::Ambient,
                focus_on_voice: true,
                ambient_level: 7,
            }),
            freshness,
        };
        s
    }

    fn nc(level: Option<u8>, voice: Option<OnOff>) -> Change {
        Change::Mode {
            mode: ModeArg::Nc,
            level,
            voice,
        }
    }

    #[test]
    fn mode_keeps_the_level_and_voice_the_device_reported_on_this_link() {
        let s = with_listening(Freshness::Snapshot {
            read_at: Timestamp::from_millis(1),
        });
        let Ok(Setting::Listening(got)) = setting(&s, &nc(None, None)) else {
            panic!("refused");
        };
        assert_eq!(got.mode, ListeningMode::NoiseCancelling);
        assert_eq!((got.ambient_level, got.focus_on_voice), (7, true));
    }

    // A WritePending refusal cannot be reached from one `dcx set` (the process holds one write),
    // so its text is pinned here: it says why and what to do, and exits through the same path as
    // every refusal.
    #[test]
    fn a_pending_write_refusal_says_what_to_do() {
        let s = with_listening(Freshness::Snapshot {
            read_at: Timestamp::from_millis(1),
        });
        let text = api_error(&s, &ApiError::WritePending);
        assert!(
            text.contains("still waiting for the device to confirm it"),
            "{text}"
        );
        assert!(text.contains("Studio Cans (WH-1000XM4)"), "{text}");
    }

    // An OPPO-family change has no gate of its own here: `setting` passes it on as given, and the
    // session's refusal of a model no owner has confirmed (the reason as the protocol crate's
    // `guard::NOT_CONFIRMED` words it) reaches the user whole, before any byte is sent.
    #[test]
    fn an_unconfirmed_oppo_model_refuses_as_not_confirmed() {
        use dc_api::oppo::{NoiseMode, OppoSetting};
        let mut s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            Some("Studio Cans".to_owned()),
            Some("Enco Free4"),
            None,
        );
        s.brand = Some(dc_core::Brand::Oppo);
        let off = OppoSetting::NoiseControl(NoiseMode::Off);
        let change = crate::oppo::OppoChange::NoiseControl {
            mode: crate::oppo::NoiseArg::Off,
        };
        assert_eq!(
            setting(&s, &Change::Oppo { change }).ok(),
            Some(Setting::Oppo(off))
        );
        let reason = "not confirmed on this model yet, so Device Center only shows its settings";
        let text = api_error(&s, &ApiError::NotSupported { reason });
        assert_eq!(
            text,
            format!(
                "device-center cannot change {}: {reason}.",
                render::device(&s)
            )
        );
    }

    // The reconnect check: a silent device keeps its link, so `dcx set` must not say its value
    // is "from an earlier connection" (M3 of the review): it was heard on this one.
    #[test]
    fn a_partial_mode_on_a_silent_device_says_when_the_value_was_heard() {
        let since = Timestamp::from_millis(1);
        let mut s = with_listening(Freshness::Stale { since });
        s.silence = Silence::Silent { last_frame: since };
        let Err(failure) = setting(&s, &nc(Some(3), None)) else {
            panic!("a stale value filled in the missing half");
        };
        let text = failure.message;
        assert!(
            text.contains(&format!(
                "the last value was heard at {} on this connection",
                render::clock_time(since)
            )),
            "{text}"
        );
        assert!(!text.contains("earlier connection"), "{text}");
        // A value from an earlier link still says so.
        s.silence = Silence::Answering;
        let Err(failure) = setting(&s, &nc(Some(3), None)) else {
            panic!("a stale value filled in the missing half");
        };
        assert!(failure.message.contains("earlier connection"));
    }

    #[test]
    fn mode_never_fills_in_from_a_stale_value() {
        let s = with_listening(Freshness::Stale {
            since: Timestamp::from_millis(1),
        });
        assert!(setting(&s, &nc(None, None)).is_err());
        assert!(setting(&s, &nc(Some(3), None)).is_err());
        let Ok(Setting::Listening(got)) = setting(&s, &nc(Some(3), Some(OnOff::Off))) else {
            panic!("refused although both were given");
        };
        assert_eq!((got.ambient_level, got.focus_on_voice), (3, false));
    }

    /// A writer that collects what the log layer writes.
    #[derive(Clone, Default)]
    struct Capture(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl io::Write for Capture {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if let Ok(mut inner) = self.0.lock() {
                inner.extend_from_slice(buf);
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn log_filter_drops_third_party_events_that_carry_addresses() {
        let capture = Capture::default();
        let layer = fmt::layer()
            .with_ansi(false)
            .with_writer({
                let capture = capture.clone();
                move || capture.clone()
            })
            .with_filter(log_filter(LogLevel::Debug));
        let subscriber = tracing_subscriber::registry().with(layer);
        tracing::subscriber::with_default(subscriber, || {
            let path = "/org/bluez/hci0/dev_AA_BB_CC_DD_EE_FF";
            tracing::debug!(target: "bluer", "object {path}");
            tracing::debug!(target: "zbus", "object {path}");
            tracing::debug!(target: "dc_api", "own event");
        });
        let text =
            String::from_utf8(capture.0.lock().map_or_default(|b| b.clone())).unwrap_or_default();
        assert!(text.contains("own event"), "{text}");
        assert!(!text.contains("AA_BB_CC_DD_EE_FF"), "{text}");
        assert!(!text.contains("object"), "{text}");
    }

    #[test]
    fn not_confirmed_names_oppo_setting() {
        let s = DeviceSnapshot::not_connected(
            DeviceId::from_bytes([1; 16]),
            Some("Studio Cans".to_owned()),
            Some("Buds Air 7"),
            Some(DeviceClass::Headphones),
        );
        // a device without OPPO readings has no value to name
        let text = not_confirmed(&s, Setting::Oppo(dc_api::oppo::OppoSetting::BassLevel(1)));
        assert!(
            text.starts_with("Not confirmed; the current value is not known"),
            "{text}"
        );
    }
}
