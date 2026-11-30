//! Starting the device manager for one `dc` run, waking on its changes, Ctrl-C, and the id-key
//! directory.

use std::io::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dc_api::frames::{FrameRecord, FrameSink, RecordedFrom, recording_line};
#[cfg(feature = "replay")]
use dc_api::testing::{self, ReplayOptions};
use dc_api::{
    ChallengeSource, DeviceManager, DeviceSnapshot, ManagerConfig, Repaint, load_or_create_id_key,
};
use dc_core::{Clock, DeviceId};

use crate::Failure;
use crate::args::Cli;

/// Frames waiting for `dc record` to write them; more are counted as dropped (bounded, rule D2).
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

/// A running device manager and what `dc` needs around it.
pub(crate) struct App {
    pub(crate) manager: DeviceManager,
    pub(crate) wake: Arc<Wake>,
    pub(crate) clock: Clock,
    /// Every frame, for `dc record`.
    pub(crate) frames: Option<Receiver<FrameRecord>>,
    /// Frames `dc record` could not queue.
    pub(crate) dropped: Arc<AtomicUsize>,
    /// Whether the frames come from a device or a replayed fixture (`--replay`).
    pub(crate) recorded_from: RecordedFrom,
}

impl App {
    /// Starts the manager on the fixtures given with `--replay`, or on the system's Bluetooth
    /// stack, and waits for the first listing of paired devices.
    pub(crate) fn start(cli: &Cli, record: bool) -> Result<Self, Failure> {
        let wake = Arc::new(Wake::default());
        let repaint_wake = Arc::clone(&wake);
        let repaint: Repaint = Arc::new(move || repaint_wake.notify());
        let clock = Clock::system();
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
                 before sharing."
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
        manager
            .listed()
            .wait()
            .map_err(|e| Failure::new(1, format!("Cannot list paired Bluetooth devices: {e}")))?;
        let recorded_from = if replay.is_empty() {
            RecordedFrom::Device
        } else {
            RecordedFrom::Replay
        };
        Ok(Self {
            manager,
            wake,
            clock,
            frames,
            dropped,
            recorded_from,
        })
    }

    /// The device's snapshot now, if it is still listed.
    pub(crate) fn device(&self, id: DeviceId) -> Option<DeviceSnapshot> {
        self.manager.devices().into_iter().find(|d| d.id == id)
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
            let devices = self.manager.devices();
            if done(&devices) {
                return (devices, true);
            }
            let left = deadline.map_or(limit, |d| d.saturating_duration_since(Instant::now()));
            if left.is_zero() {
                return (devices, false);
            }
            self.wake.wait(left);
        }
    }

    /// Closes every link (rule D4) and stops the manager. Returns the frame queue (for `dc
    /// record` to take the last frames) and how many frames it could not hold.
    pub(crate) fn stop(self) -> (Option<Receiver<FrameRecord>>, usize) {
        let _ = self.manager.shutdown().wait();
        (self.frames, self.dropped.load(Ordering::Relaxed))
    }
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
    // shows them as they are.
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
    Failure::new(1, format!("device-center could not start: {e}"))
}

#[cfg(feature = "replay")]
fn start_replay(
    paths: &[PathBuf],
    clock: Clock,
    repaint: Repaint,
    mut config: ManagerConfig,
) -> Result<DeviceManager, Failure> {
    let (transport, challenge) = replayed(paths)?;
    if let Some(challenge) = challenge {
        config.challenge = ChallengeSource::Fixed(challenge);
    }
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
    Err(Failure::new(1, "This build of dc cannot replay fixtures."))
}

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
    // A replayed Xiaomi or Redmi session opens with the challenge its fixture was written with;
    // every link of one run draws the same one, so the fixtures must agree on it.
    let mut challenges = texts.iter().filter_map(|t| testing::replay_challenge(t));
    let challenge = challenges.next();
    if challenges.any(|c| Some(c) != challenge) {
        return Err(Failure::new(
            2,
            "The replayed Xiaomi fixtures must use the same challenge.",
        ));
    }
    let transport = testing::recorded_many(&devices)
        .map_err(|e| Failure::new(1, format!("Cannot replay the fixtures: {e}")))?;
    Ok((transport, challenge))
}

/// Where the device-id key lives: the user's data directory, `device-center` inside it.
fn data_dir() -> Result<PathBuf, Failure> {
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

/// A future that resolves on Ctrl-C. On Unix the handler is installed before this returns.
#[cfg(unix)]
fn interrupt_listener() -> std::io::Result<impl Future<Output = ()>> {
    let mut signal = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::interrupt())?;
    Ok(async move {
        let _ = signal.recv().await;
    })
}

#[cfg(not(unix))]
fn interrupt_listener() -> std::io::Result<impl Future<Output = ()>> {
    Ok(async {
        let _ = tokio::signal::ctrl_c().await;
    })
}
