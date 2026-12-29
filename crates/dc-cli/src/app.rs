//! Starting the device manager for one `dcx` run, waking on its changes, Ctrl-C, and the id-key
//! directory.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dc_api::check::Report;
use dc_api::control::Client;
use dc_api::frames::{FrameRecord, FrameSink, RecordedFrom, recording_line};
use dc_api::passive::{Passive, Starter};
#[cfg(feature = "replay")]
use dc_api::testing::{self, ReplayOptions};
use dc_api::{
    ApiError, DeviceManager, DeviceSnapshot, LinkChange, ManagerConfig, Repaint, Setting, Ticket,
    WriteOutcome, load_or_create_id_key,
};
use dc_core::{Clock, DeviceId};

use crate::Failure;
use crate::args::{Cli, Command};

/// Frames waiting for `dcx record` to write them; more are counted as dropped (bounded, rule D2).
const FRAME_QUEUE: usize = 4096;

/// Wakes the main thread when the device API reports a change (its repaint callback), or on
/// Ctrl-C.
#[derive(Default)]
pub(crate) struct Wake {
    dirty: Mutex<bool>,
    ready: Condvar,
}

impl Wake {
    pub(crate) fn notify(&self) {
        *self.dirty.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.ready.notify_all();
    }

    /// Waits until notified or `limit` passes.
    pub(crate) fn wait(&self, limit: Duration) {
        let dirty = self.dirty.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut dirty, _) = self
            .ready
            .wait_timeout_while(dirty, limit, |d| !*d)
            .unwrap_or_else(PoisonError::into_inner);
        *dirty = false;
    }
}

/// Where devices are read and changed.
pub(crate) enum Devices {
    /// Over Bluetooth, from this process.
    Own(DeviceManager),
    /// Through the running app, which holds the devices' control channels.
    Running(Client),
}

impl Devices {
    pub(crate) fn set(&self, id: &DeviceId, setting: Setting) -> Ticket<WriteOutcome> {
        match self {
            Self::Own(manager) => manager.set(id, setting),
            Self::Running(client) => client.set(id, setting),
        }
    }

    pub(crate) fn connect(&self, id: &DeviceId) -> Ticket<LinkChange> {
        match self {
            Self::Own(manager) => manager.connect(id),
            Self::Running(client) => client.connect(id),
        }
    }

    pub(crate) fn check(&self, id: &DeviceId) -> Ticket<Report> {
        match self {
            Self::Own(manager) => manager.check(id),
            Self::Running(client) => client.check(id),
        }
    }

    pub(crate) fn disconnect(&self, id: &DeviceId) -> Ticket<LinkChange> {
        match self {
            Self::Own(manager) => manager.disconnect(id),
            Self::Running(client) => client.disconnect(id),
        }
    }
}

/// The devices and what `dcx` needs around them.
pub(crate) struct App {
    pub(crate) manager: Devices,
    pub(crate) wake: Arc<Wake>,
    pub(crate) clock: Clock,
    /// Every frame, for `dcx record`.
    pub(crate) frames: Option<Receiver<FrameRecord>>,
    /// Frames `dcx record` could not queue.
    pub(crate) dropped: Arc<AtomicUsize>,
    /// Whether the frames come from a device or a replayed fixture (`--replay`).
    pub(crate) recorded_from: RecordedFrom,
}

impl App {
    /// Starts the manager on the fixtures given with `--replay`, or on the system's Bluetooth
    /// stack, and waits for the first listing of paired devices.
    pub(crate) fn start(cli: &Cli, record: bool) -> Result<Self, Failure> {
        Self::start_with(cli, record, Arc::new(Wake::default()))
    }

    /// [`App::start`], waking `wake`.
    pub(crate) fn start_with(cli: &Cli, record: bool, wake: Arc<Wake>) -> Result<Self, Failure> {
        let repaint_wake = Arc::clone(&wake);
        let repaint: Repaint = Arc::new(move || repaint_wake.notify());
        let clock = Clock::system();
        if asks_the_app(cli)
            && let Some(client) =
                Client::find(Arc::clone(&repaint)).map_err(|e| Failure::new(1, e.to_string()))?
        {
            return Self::running(client, wake, clock);
        }
        let key =
            load_or_create_id_key(&data_dir()?).map_err(|e| Failure::new(1, e.to_string()))?;
        let dropped = Arc::new(AtomicUsize::new(0));
        let (frames_tx, frames) = if record {
            let (tx, rx) = sync_channel(FRAME_QUEUE);
            (Some(tx), Some(rx))
        } else {
            (None, None)
        };
        let config = ManagerConfig {
            frames: frame_sink(cli.trace_frames, frames_tx, Arc::clone(&dropped)),
            ..ManagerConfig::new(key)
        };
        if cli.trace_frames {
            let _ = writeln!(
                std::io::stderr().lock(),
                "Frame tracing is on: every raw frame to and from a device is printed to stderr, \
                 tagged with the device's short id. Frames can contain personal data; check them \
                 before sharing. Microphone sound from AirPods is never printed."
            );
        }
        #[cfg(feature = "replay")]
        let replay: &[PathBuf] = &cli.replay;
        #[cfg(not(feature = "replay"))]
        let replay: &[PathBuf] = &[];
        let manager = if replay.is_empty() {
            DeviceManager::start_system(clock.clone(), repaint, config)
                .map_err(|e| start_failure(&e))?
        } else {
            start_replay(replay, clock.clone(), repaint, config)?
        };
        manager.listed().wait().map_err(|e| listing_failure(&e))?;
        let recorded_from = if replay.is_empty() {
            RecordedFrom::Device
        } else {
            RecordedFrom::Replay
        };
        Ok(Self {
            manager: Devices::Own(manager),
            wake,
            clock,
            frames,
            dropped,
            recorded_from,
        })
    }

    /// Uses the running app once it has sent every device.
    fn running(client: Client, wake: Arc<Wake>, clock: Clock) -> Result<Self, Failure> {
        client.listed().wait().map_err(|e| listing_failure(&e))?;
        Ok(Self {
            manager: Devices::Running(client),
            wake,
            clock,
            frames: None,
            dropped: Arc::default(),
            recorded_from: RecordedFrom::Device,
        })
    }

    /// This process's own device manager, for what the running app is never asked to do.
    pub(crate) fn own(&self) -> Result<&DeviceManager, Failure> {
        match &self.manager {
            Devices::Own(manager) => Ok(manager),
            Devices::Running(_) => Err(Failure::new(1, "Close Device Center and try again.")),
        }
    }

    /// An error once the running app has closed: nothing it sent is current any more.
    pub(crate) fn still_there(&self) -> Result<(), Failure> {
        match &self.manager {
            Devices::Running(client) if client.closed() => {
                Err(Failure::new(1, "Device Center was closed. Try again."))
            }
            Devices::Own(_) | Devices::Running(_) => Ok(()),
        }
    }

    /// Every device as the CLI shows it: a silent device's readings are stale as of its last
    /// frame ([`DeviceSnapshot::shown`]), never live.
    pub(crate) fn devices(&self) -> Vec<DeviceSnapshot> {
        let devices = match &self.manager {
            Devices::Own(manager) => manager.devices(),
            Devices::Running(client) => client.devices(),
        };
        devices.iter().map(DeviceSnapshot::shown).collect()
    }

    /// The device's snapshot now, if it is still listed.
    pub(crate) fn device(&self, id: DeviceId) -> Option<DeviceSnapshot> {
        self.devices().into_iter().find(|d| d.id == id)
    }

    /// Waits on changes until `done` holds for the device list or `limit` passes; returns the
    /// list then and whether `done` held.
    pub(crate) fn wait_for(
        &self,
        limit: Duration,
        done: impl Fn(&[DeviceSnapshot]) -> bool,
    ) -> (Vec<DeviceSnapshot>, bool) {
        let deadline = Instant::now().checked_add(limit);
        loop {
            let devices = self.devices();
            if done(&devices) {
                return (devices, true);
            }
            let left = deadline.map_or(limit, |d| d.saturating_duration_since(Instant::now()));
            if left.is_zero() || self.still_there().is_err() {
                return (devices, false);
            }
            self.wake.wait(left);
        }
    }

    /// Closes every link (rule D4) and stops the manager. Returns the frame queue (for `dcx
    /// record` to take the last frames) and how many frames it could not hold.
    pub(crate) fn stop(self) -> (Option<Receiver<FrameRecord>>, usize) {
        match self.manager {
            Devices::Own(manager) => drop(manager.shutdown().wait()),
            // The app keeps its links; the client is dropped here.
            Devices::Running(_client) => {}
        }
        (self.frames, self.dropped.load(Ordering::Relaxed))
    }
}

/// Our devices for `dcx batteries --passive`: the running app's, or listed without opening any.
/// With `--replay`, the replayed devices and no app.
pub(crate) fn passive(cli: &Cli, wake: &Arc<Wake>) -> Result<Passive, Failure> {
    let key = load_or_create_id_key(&data_dir()?).map_err(|e| Failure::new(1, e.to_string()))?;
    let woken = Arc::clone(wake);
    let repaint: Repaint = Arc::new(move || woken.notify());
    #[cfg(feature = "replay")]
    if !cli.replay.is_empty() {
        let (transport, _) = replayed(&cli.replay)?;
        let start: Starter = Box::new(move |config, repaint| {
            DeviceManager::start(
                Arc::clone(&transport) as _,
                Clock::system(),
                repaint,
                config,
            )
        });
        return Passive::without_app(key, start, repaint).map_err(|e| start_failure(&e));
    }
    #[cfg(not(feature = "replay"))]
    let _ = cli;
    let start: Starter =
        Box::new(|config, repaint| DeviceManager::start_system(Clock::system(), repaint, config));
    Passive::start(key, start, repaint).map_err(|e| start_failure(&e))
}

fn listing_failure(e: &ApiError) -> Failure {
    let message = if *e == ApiError::BluetoothServiceGone {
        // It says itself what is the matter.
        e.to_string()
    } else {
        format!("Cannot list paired Bluetooth devices: {e}")
    };
    Failure::of_bluetooth(message, e)
}

/// Whether the command is one a running app can answer. Replayed devices are never the app's, and
/// raw frames, scanning and pairing do not go through it.
fn asks_the_app(cli: &Cli) -> bool {
    #[cfg(feature = "replay")]
    if !cli.replay.is_empty() {
        return false;
    }
    let answers = match &cli.command {
        Command::List
        | Command::Status { .. }
        | Command::Set { .. }
        | Command::Try { .. }
        | Command::Connect { .. }
        | Command::Disconnect { .. }
        | Command::Check { .. }
        | Command::Report(_)
        | Command::SoundPreset { .. }
        | Command::Watch { .. }
        | Command::Batteries { .. }
        | Command::Shortcut { .. }
        // One that puts a scene on does it as `dcx scene use`.
        | Command::Action { .. }
        | Command::Scene { .. } => true,
        // The app does not run the headsets with a dongle, and does not answer for the mice and keyboards.
        Command::Scan { .. }
        | Command::Pair { .. }
        | Command::Headset { .. }
        | Command::Input { .. }
        | Command::Soundfix { .. }
        | Command::Music { .. }
        | Command::Record { .. }
        | Command::Update { .. }
        | Command::Waybar { .. }
        | Command::Widget { .. } => false,
    };
    answers && !cli.trace_frames
}

fn frame_sink(
    trace: bool,
    record: Option<SyncSender<FrameRecord>>,
    dropped: Arc<AtomicUsize>,
) -> Option<FrameSink> {
    if !trace && record.is_none() {
        return None;
    }
    // A recording gets masked frames (and so does tracing during a recording); tracing alone
    // shows them as they are, but never the microphone's sound.
    let make = if record.is_some() {
        FrameSink::masked
    } else {
        FrameSink::new
    };
    Some(make(move |r: &FrameRecord| {
        if trace {
            // Short id only: never the address or the name (rule D7).
            let _ = writeln!(
                std::io::stderr().lock(),
                "frame {} link {}: {}",
                r.device.short(),
                r.link,
                recording_line(r).trim_end()
            );
        }
        if let Some(tx) = &record
            && tx.try_send(r.clone()).is_err()
        {
            dropped.fetch_add(1, Ordering::Relaxed);
        }
    }))
}

fn start_failure(e: &dc_api::ApiError) -> Failure {
    Failure::of_bluetooth(format!("device-center could not start: {e}"), e)
}

#[cfg(feature = "replay")]
fn start_replay(
    paths: &[PathBuf],
    clock: Clock,
    repaint: Repaint,
    config: ManagerConfig,
) -> Result<DeviceManager, Failure> {
    let (transport, xiaomi_challenge) = replayed(paths)?;
    let config = ManagerConfig {
        xiaomi_challenge,
        ..config
    };
    DeviceManager::start(transport, clock, repaint, config).map_err(|e| start_failure(&e))
}

/// Unreachable: without the `replay` feature there is no `--replay` option to fill `paths`.
#[cfg(not(feature = "replay"))]
fn start_replay(
    _paths: &[PathBuf],
    _clock: Clock,
    _repaint: Repaint,
    _config: ManagerConfig,
) -> Result<DeviceManager, Failure> {
    Err(Failure::new(1, "This build of dcx cannot replay fixtures."))
}

/// The transport replaying `paths`, and the handshake challenge of the first Xiaomi fixture among
/// them: a replayed Xiaomi session must send the recorded one.
#[cfg(feature = "replay")]
fn replayed(paths: &[PathBuf]) -> Result<(testing::ReplayTransport, Option<[u8; 16]>), Failure> {
    let mut texts = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(path).map_err(|e| {
            Failure::new(
                1,
                format!("Cannot read the fixture {}: {e}", path.display()),
            )
        })?;
        texts.push(text);
    }
    let devices: Vec<(&str, ReplayOptions)> = texts
        .iter()
        .map(|t| (t.as_str(), ReplayOptions::default()))
        .collect();
    let challenge = texts.iter().find_map(|t| testing::replay_challenge(t));
    let transport = testing::recorded_many(&devices)
        .map_err(|e| Failure::new(1, format!("Cannot replay the fixtures: {e}")))?;
    Ok((transport, challenge))
}

/// Where the device-id key lives: the user's data directory, `device-center` inside it.
pub(crate) fn data_dir() -> Result<PathBuf, Failure> {
    let var = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = if cfg!(windows) {
        var("APPDATA")
    } else if cfg!(target_os = "macos") {
        var("HOME").map(|h| h.join("Library").join("Application Support"))
    } else {
        var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local").join("share")))
    };
    base.map(|b| b.join("device-center")).ok_or_else(|| {
        Failure::new(
            1,
            "Cannot find your data directory to keep the device-id key in (set HOME)",
        )
    })
}

/// Sets the returned flag and wakes `wake` on Ctrl-C. Returns once the handler is installed.
pub(crate) fn on_interrupt(wake: Arc<Wake>) -> Result<Arc<AtomicBool>, Failure> {
    let flag = Arc::new(AtomicBool::new(false));
    let set = Arc::clone(&flag);
    let (ready_tx, ready_rx) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::Builder::new()
        .name("dc-interrupt".to_owned())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(e) => {
                    let _ = ready_tx.send(Err(e.to_string()));
                    return;
                }
            };
            runtime.block_on(async move {
                match interrupt_listener() {
                    Ok(listener) => {
                        let _ = ready_tx.send(Ok(()));
                        listener.await;
                        set.store(true, Ordering::SeqCst);
                        wake.notify();
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e.to_string()));
                    }
                }
            });
        })
        .map_err(|e| Failure::new(1, format!("Cannot watch for Ctrl-C: {e}")))?;
    match ready_rx.recv() {
        Ok(Ok(())) => Ok(flag),
        Ok(Err(e)) => Err(Failure::new(1, format!("Cannot watch for Ctrl-C: {e}"))),
        Err(_) => Err(Failure::new(1, "Cannot watch for Ctrl-C")),
    }
}

/// A future that resolves on Ctrl-C, and when the terminal is closed or the program is to end. On Unix the handler is installed before this returns.
#[cfg(unix)]
fn interrupt_listener() -> std::io::Result<impl Future<Output = ()>> {
    use tokio::signal::unix::{SignalKind, signal};

    let mut interrupt = signal(SignalKind::interrupt())?;
    // What a closed terminal and a system that shuts down send: a command that has something to put back does it then, too.
    let mut hangup = signal(SignalKind::hangup())?;
    let mut end = signal(SignalKind::terminate())?;
    Ok(async move {
        tokio::select! {
            _ = interrupt.recv() => {}
            _ = hangup.recv() => {}
            _ = end.recv() => {}
        }
    })
}

/// On Windows the handler is installed before this returns, so a Ctrl-C after "ready" is caught.
#[cfg(windows)]
fn interrupt_listener() -> std::io::Result<impl Future<Output = ()>> {
    let mut ctrl_c = tokio::signal::windows::ctrl_c()?;
    // The window of the console is closed: Windows waits a few seconds for the program.
    let mut close = tokio::signal::windows::ctrl_close()?;
    Ok(async move {
        tokio::select! {
            _ = ctrl_c.recv() => {}
            _ = close.recv() => {}
        }
    })
}

/// Other systems have no Ctrl-C handler here; report it rather than pretend to have interrupted.
#[cfg(not(any(unix, windows)))]
fn interrupt_listener() -> std::io::Result<std::future::Ready<()>> {
    Err(std::io::Error::new(
        std::io::ErrorKind::Unsupported,
        "no Ctrl-C handling on this operating system",
    ))
}

/// The reconnect check as `dcx` shows it, end to end: a replayed session on a paused clock whose
/// device stops answering, read back through the same `App` calls the commands use. Each test
/// fails if `App::devices` hands out the manager's snapshot unchanged (without
/// `DeviceSnapshot::shown`): the device would read "connected" with its values live.
#[cfg(all(test, feature = "replay"))]
#[allow(
    clippy::unwrap_used,
    clippy::arithmetic_side_effects,
    reason = "test helpers outside #[test] functions: a rig that cannot start must stop the test; millisecond counters are bounded"
)]
mod tests {
    use tokio::runtime::{Builder, Runtime};

    use super::*;
    use crate::render;

    // derived-upstream: the init exchange of the XM4 (sonySocketV1.js, c7d169b); its last frame
    // is at 260 ms, so the status request is due at 60 260 ms.
    const INIT: &str = include_str!("../../dc-api/tests/fixtures/xm4_init_derived.txt");
    // derived-upstream: our battery GET (the request the init sends, `_getCurrentState`) with our
    // seq 1 after the 13 init commands, as the dc-api silence tests have it (seq 1, checksum 1f).
    const PROBE_OUT: &str = "60260 out 3e 0c 01 00 00 00 02 10 00 1f 3c\n";
    // derived-upstream: a battery notification (NTFY 55%, device seq 1) and our ACK of it, as
    // `NTFY_55` of the dc-api session tests, delivered at 70 s.
    const NTFY: &str = "70000 in 3e 0c 01 00 00 00 04 13 00 37 00 5b 3c\n\
                        70000 out 3e 01 00 00 00 00 00 01 3c\n";

    fn run(rt: &Runtime, ms: u64) {
        let mut left = ms;
        while left > 0 {
            let step = left.min(100);
            left -= step;
            rt.block_on(async move {
                tokio::time::sleep(Duration::from_millis(step)).await;
                for _ in 0..32 {
                    tokio::task::yield_now().await;
                }
            });
        }
    }

    fn app(rt: &Runtime, text: &str) -> App {
        let _guard = rt.enter();
        let start = tokio::time::Instant::now();
        let clock = Clock::from_source(Arc::new(move || {
            dc_core::Timestamp::from_millis(i64::try_from(start.elapsed().as_millis()).unwrap_or(0))
        }));
        let wake = Arc::new(Wake::default());
        let notify = Arc::clone(&wake);
        let repaint: Repaint = Arc::new(move || notify.notify());
        let transport = testing::recorded(text, ReplayOptions::default()).unwrap();
        let config = ManagerConfig {
            xiaomi_challenge: testing::replay_challenge(text),
            ..ManagerConfig::new([7; 32])
        };
        let manager = testing::start_on(rt.handle(), transport, clock.clone(), repaint, config);
        App {
            manager: Devices::Own(manager),
            wake,
            clock,
            frames: None,
            dropped: Arc::new(AtomicUsize::new(0)),
            recorded_from: RecordedFrom::Replay,
        }
    }

    fn rt() -> Runtime {
        Builder::new_current_thread()
            .enable_time()
            .start_paused(true)
            .build()
            .unwrap()
    }

    fn battery_text(s: &DeviceSnapshot) -> String {
        render::status_lines(s)
            .into_iter()
            .find(|(label, _)| label.starts_with("Battery"))
            .map(|(_, text)| text)
            .unwrap()
    }

    #[test]
    fn a_device_that_stopped_answering_reads_not_responding_with_stale_values() {
        let rt = rt();
        let app = app(&rt, &format!("{INIT}{PROBE_OUT}"));
        run(&rt, 30_000);
        let id = app.devices().first().unwrap().id;
        let now = app.device(id).unwrap();
        assert!(render::header(&now).contains("connected since"));
        assert!(battery_text(&now).contains("72%"), "{}", battery_text(&now));
        assert!(!battery_text(&now).contains("stale"));
        // 65.26 s after the link opened: judged not answering since the last frame, at 260 ms.
        run(&rt, 40_000);
        for shown in vec![
            app.device(id).unwrap(),
            app.devices().into_iter().next().unwrap(),
            app.wait_for(Duration::ZERO, |_| true).0.remove(0),
            crate::find(&app, "Studio Cans").unwrap(),
        ]
        .into_boxed_slice()
        {
            let header = render::header(&shown);
            assert!(
                header.contains("not responding (no reply since"),
                "{header}"
            );
            assert!(render::list_line(&shown).contains("not responding (no reply since"));
            let battery = battery_text(&shown);
            assert!(battery.contains("stale since"), "{battery}");
            assert!(
                !battery.contains("live") && !battery.contains("read "),
                "{battery}"
            );
        }
    }

    // `dcx watch` prints a line when the header changes: Answering, Silent, Answering again.
    #[test]
    fn the_header_watch_prints_changes_when_the_device_goes_silent_and_answers_again() {
        let rt = rt();
        let app = app(&rt, &format!("{INIT}{PROBE_OUT}{NTFY}"));
        run(&rt, 30_000);
        let id = app.devices().first().unwrap().id;
        let before = render::header(&app.device(id).unwrap());
        run(&rt, 36_000);
        let silent = render::header(&app.device(id).unwrap());
        assert_ne!(before, silent);
        assert!(
            silent.contains("not responding (no reply since"),
            "{silent}"
        );
        run(&rt, 5_000);
        let answering = render::header(&app.device(id).unwrap());
        assert!(answering.contains("connected since"), "{answering}");
        assert!(!answering.contains("not responding"), "{answering}");
        assert_eq!(app.device(id).unwrap().silence, dc_api::Silence::Answering);
    }
}
