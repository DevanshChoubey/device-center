//! Render health for `--log`: what became of each frame the window wanted, so a window that
//! stops drawing leaves a trail on stderr (diagnostics only; nothing here changes how a frame is
//! drawn).
//!
//! [`RenderHealth`] is a pure state machine: events go in with the time they happened, and
//! [`Note`]s (the lines to log) come out. [`RenderWatch`] shares one between the frame path, the
//! renderer's surface callback, the waker and a watchdog thread, and writes the notes through
//! `tracing` after it lets go of the lock.
//!
//! What is seen, and from where:
//! - a pass of the app (`logic`), and whether `ui` followed it (eframe runs `logic` alone when it
//!   thinks the window is minimised or covered);
//! - every surface status other than Success that egui-wgpu hands to `on_surface_status`, with
//!   the action taken (Suboptimal frames are drawn by egui-wgpu and never reach the callback);
//! - a frame drawn: an empty paint callback that egui-wgpu runs only once it has a surface
//!   texture to draw into;
//! - a repaint asked for by the app's own waker.

use std::fmt;
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::time::{Duration, Instant};

use eframe::egui;
use eframe::egui_wgpu::{self, SurfaceErrorAction};
use eframe::wgpu::{self, CurrentSurfaceTexture};

/// How long a wanted frame may stay undrawn before one line at warn.
pub const STALL_AFTER: Duration = Duration::from_secs(5);
/// How often a stall that goes on is written again.
pub const STALL_REPEAT: Duration = Duration::from_secs(60);
/// A run of the same miss is written at counts 1, 2, 4, 8 … and also when this long has passed
/// since its last line.
pub const RUN_NOTE_EVERY: Duration = Duration::from_secs(10);
/// How often passes are summed up at debug, while there are passes.
pub const HEARTBEAT_EVERY: Duration = Duration::from_secs(30);
/// How often the watchdog thread looks for a stall.
pub const WATCHDOG_TICK: Duration = Duration::from_secs(1);

/// A surface status other than Success.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// Acquiring the next texture timed out.
    Timeout,
    /// The surface no longer matches the window.
    Outdated,
    /// The surface was lost.
    Lost,
    /// The window is occluded.
    Occluded,
    /// The texture was usable but no longer optimal.
    Suboptimal,
    /// A validation error.
    Validation,
}

impl Status {
    /// The status of `status`, or `None` for Success.
    pub fn of(status: &CurrentSurfaceTexture) -> Option<Self> {
        match status {
            CurrentSurfaceTexture::Success(_) => None,
            CurrentSurfaceTexture::Suboptimal(_) => Some(Self::Suboptimal),
            CurrentSurfaceTexture::Timeout => Some(Self::Timeout),
            CurrentSurfaceTexture::Occluded => Some(Self::Occluded),
            CurrentSurfaceTexture::Outdated => Some(Self::Outdated),
            CurrentSurfaceTexture::Lost => Some(Self::Lost),
            CurrentSurfaceTexture::Validation => Some(Self::Validation),
        }
    }
}

/// What the renderer did about a status.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Reconfigured the surface and asked for the next frame.
    Reconfigure,
    /// Recreates the surface at the next frame, which it asked for.
    RecreateSurface,
    /// Skipped the frame and asked for nothing.
    SkipFrame,
}

impl From<&SurfaceErrorAction> for Action {
    fn from(action: &SurfaceErrorAction) -> Self {
        match action {
            SurfaceErrorAction::Reconfigure => Self::Reconfigure,
            SurfaceErrorAction::RecreateSurface => Self::RecreateSurface,
            SurfaceErrorAction::SkipFrame => Self::SkipFrame,
        }
    }
}

/// A pass that did not end in a drawn frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Miss {
    /// The renderer got this status instead of a texture.
    Surface(Status),
    /// eframe ran the app's logic without its ui, so nothing was painted (it does so when the
    /// window reports itself minimised or occluded).
    LogicOnly,
    /// The ui ran but no frame was drawn and no status was reported.
    Unpainted,
}

/// The window as the platform reports it; `None` is unknown.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct View {
    /// The window has keyboard focus.
    pub focused: Option<bool>,
    /// The window is minimised.
    pub minimized: Option<bool>,
    /// The window is fully covered (winit reports it on X11 only).
    pub occluded: Option<bool>,
    /// The app itself shows the window (it is not hidden in the tray).
    pub shown: bool,
}

/// One line to log.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Note {
    /// The first frame of the window was drawn.
    FirstFrame,
    /// A pass missed its frame; `run` is how many of the same miss came in a row.
    Missed {
        /// What happened.
        miss: Miss,
        /// What the renderer did about it (surface statuses only).
        action: Option<Action>,
        /// How many of this miss in a row, this one included.
        run: u64,
    },
    /// A run of one miss ended with another miss.
    RunEnded {
        /// The miss of the run.
        miss: Miss,
        /// How many came in a row.
        run: u64,
        /// From the run's first to its last.
        lasted: Duration,
    },
    /// A frame was drawn again after misses or a stall.
    Recovered {
        /// Passes that missed since the last drawn frame.
        missed: u64,
        /// From the first wanted, undrawn frame to this one.
        waited: Duration,
        /// The last run before it, if any.
        last: Option<(Miss, u64)>,
    },
    /// A frame has been wanted for a while and none was drawn.
    Stalled {
        /// Since the first wanted, undrawn frame.
        waiting: Duration,
        /// Passes of the app since the last drawn frame.
        passes: u64,
        /// Passes that missed since then.
        missed: u64,
        /// The run going on, if any.
        last: Option<(Miss, u64)>,
        /// The window as last reported, if a pass ran.
        view: Option<View>,
    },
    /// The window's reported state changed.
    ViewChanged {
        /// Before (`None` at the first pass).
        from: Option<View>,
        /// Now.
        to: View,
    },
    /// Passes and drawn frames over the last stretch.
    Heartbeat {
        /// Passes of the app.
        passes: u64,
        /// Frames drawn.
        drawn: u64,
        /// The stretch.
        over: Duration,
    },
}

/// How loud a [`Note`] is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    /// `tracing::warn!`.
    Warn,
    /// `tracing::info!`.
    Info,
    /// `tracing::debug!`.
    Debug,
}

impl Note {
    /// The level the note is written at.
    pub fn level(&self) -> Level {
        match self {
            Note::Stalled { .. } => Level::Warn,
            Note::FirstFrame
            | Note::Missed { .. }
            | Note::RunEnded { .. }
            | Note::Recovered { .. } => Level::Info,
            Note::ViewChanged { .. } | Note::Heartbeat { .. } => Level::Debug,
        }
    }
}

/// Whether the `run`th miss in a row is written, `since_noted` after the run's last line: at
/// counts 1, 2, 4, 8 …, and at any count once [`RUN_NOTE_EVERY`] has passed.
pub fn should_note(run: u64, since_noted: Duration) -> bool {
    run.is_power_of_two() || since_noted >= RUN_NOTE_EVERY
}

/// The run of one miss going on.
#[derive(Clone, Copy, Debug)]
struct Run {
    miss: Miss,
    count: u64,
    started: Instant,
    last: Instant,
    noted_at: Instant,
    noted_count: u64,
}

/// Where the pass going on is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Stage {
    /// No pass, or its frame was drawn or reported.
    #[default]
    Idle,
    /// `logic` ran and `ui` has not yet.
    Logic,
    /// `ui` ran and its frame was neither drawn nor reported.
    Ui,
}

/// What became of the frames the window wanted (see the module docs).
#[derive(Debug, Default)]
pub struct RenderHealth {
    open: bool,
    stage: Stage,
    run: Option<Run>,
    /// Misses since the last drawn frame.
    missed: u64,
    /// Passes since the last drawn frame.
    passes: u64,
    /// The first wanted frame not drawn yet.
    waiting_since: Option<Instant>,
    stall_noted_at: Option<Instant>,
    view: Option<View>,
    /// When the app asked to be woken next (its own `request_repaint_after`).
    due: Option<Instant>,
    drawn_any: bool,
    beat_since: Option<Instant>,
    beat_passes: u64,
    beat_drawn: u64,
}

impl RenderHealth {
    /// A window opened.
    pub fn opened(&mut self) {
        *self = Self {
            open: true,
            ..Self::default()
        };
    }

    /// The window closed: nothing is wanted until the next one opens.
    pub fn closed(&mut self) {
        *self = Self::default();
    }

    /// A pass of the app began (`logic`), with the window as the platform reports it. A
    /// `rerun` is the same frame's pass run again because egui discarded the first
    /// (`request_discard`): it only starts over.
    pub fn pass(&mut self, now: Instant, rerun: bool, view: View) -> Vec<Note> {
        let mut notes = Vec::new();
        if rerun {
            self.stage = Stage::Logic;
            return notes;
        }
        if self.due.is_some_and(|due| due <= now) {
            self.due = None;
        }
        if self.view != Some(view) {
            notes.push(Note::ViewChanged {
                from: self.view,
                to: view,
            });
            self.view = Some(view);
        }
        match self.beat_since {
            None => self.beat_since = Some(now),
            Some(since) => {
                let over = now.saturating_duration_since(since);
                if over >= HEARTBEAT_EVERY {
                    notes.push(Note::Heartbeat {
                        passes: self.beat_passes,
                        drawn: self.beat_drawn,
                        over,
                    });
                    self.beat_since = Some(now);
                    self.beat_passes = 0;
                    self.beat_drawn = 0;
                }
            }
        }
        match self.stage {
            Stage::Idle => {}
            Stage::Logic => notes.extend(self.miss(now, Miss::LogicOnly, None)),
            Stage::Ui => notes.extend(self.miss(now, Miss::Unpainted, None)),
        }
        self.stage = Stage::Logic;
        self.passes = self.passes.saturating_add(1);
        self.beat_passes = self.beat_passes.saturating_add(1);
        notes
    }

    /// The ui ran: a frame is to be painted.
    pub fn ui(&mut self, now: Instant) {
        self.stage = Stage::Ui;
        self.want(now);
    }

    /// The renderer got `status` instead of a texture and did `action`.
    pub fn surface(&mut self, now: Instant, status: Status, action: Action) -> Vec<Note> {
        self.stage = Stage::Idle;
        self.miss(now, Miss::Surface(status), Some(action))
    }

    /// A frame was drawn.
    pub fn drawn(&mut self, now: Instant) -> Vec<Note> {
        let mut notes = Vec::new();
        self.stage = Stage::Idle;
        if !self.drawn_any {
            self.drawn_any = true;
            notes.push(Note::FirstFrame);
        }
        if self.missed > 0 || self.stall_noted_at.is_some() {
            notes.push(Note::Recovered {
                missed: self.missed,
                waited: self
                    .waiting_since
                    .map_or(Duration::ZERO, |since| now.saturating_duration_since(since)),
                last: self.run.map(|run| (run.miss, run.count)),
            });
        }
        self.run = None;
        self.missed = 0;
        self.passes = 0;
        self.waiting_since = None;
        self.stall_noted_at = None;
        self.beat_drawn = self.beat_drawn.saturating_add(1);
        notes
    }

    /// The app asked for a repaint.
    pub fn requested(&mut self, now: Instant) {
        self.want(now);
    }

    /// The app asked to be woken at `at` (`request_repaint_after`): a pass is due then, and none
    /// following is a stall even when nothing else asks for a frame.
    pub fn repaint_due(&mut self, at: Instant) {
        if self.open {
            self.due = Some(self.due.map_or(at, |due| due.min(at)));
        }
    }

    /// Looks for a stall: one note at most. A window that is minimised or hidden in the tray is
    /// expected not to draw.
    pub fn check(&mut self, now: Instant) -> Option<Note> {
        let overdue = self.due.filter(|due| *due <= now);
        let since = match (self.waiting_since, overdue) {
            (Some(wanted), Some(due)) => wanted.min(due),
            (Some(since), None) | (None, Some(since)) => since,
            (None, None) => return None,
        };
        let waiting = now.saturating_duration_since(since);
        let resting = self
            .view
            .is_some_and(|v| !v.shown || v.minimized == Some(true));
        if !self.open || resting || waiting < STALL_AFTER {
            return None;
        }
        if let Some(noted) = self.stall_noted_at
            && now.saturating_duration_since(noted) < STALL_REPEAT
        {
            return None;
        }
        self.stall_noted_at = Some(now);
        Some(Note::Stalled {
            waiting,
            passes: self.passes,
            missed: self.missed,
            last: self.run.map(|run| (run.miss, run.count)),
            view: self.view,
        })
    }

    /// A frame is wanted from `now`, unless one already was.
    fn want(&mut self, now: Instant) {
        if self.open && self.waiting_since.is_none() {
            self.waiting_since = Some(now);
        }
    }

    /// Counts a miss in its run, and says what to write.
    fn miss(&mut self, now: Instant, miss: Miss, action: Option<Action>) -> Vec<Note> {
        let mut notes = Vec::new();
        self.missed = self.missed.saturating_add(1);
        self.want(now);
        let run = match self.run {
            Some(run) if run.miss == miss => Run {
                count: run.count.saturating_add(1),
                last: now,
                ..run
            },
            ended => {
                if let Some(old) = ended
                    && old.noted_count != old.count
                {
                    notes.push(Note::RunEnded {
                        miss: old.miss,
                        run: old.count,
                        lasted: old.last.saturating_duration_since(old.started),
                    });
                }
                Run {
                    miss,
                    count: 1,
                    started: now,
                    last: now,
                    noted_at: now,
                    noted_count: 0,
                }
            }
        };
        let since_noted = now.saturating_duration_since(run.noted_at);
        self.run = Some(if should_note(run.count, since_noted) {
            notes.push(Note::Missed {
                miss,
                action,
                run: run.count,
            });
            Run {
                noted_at: now,
                noted_count: run.count,
                ..run
            }
        } else {
            run
        });
        notes
    }
}

impl fmt::Display for Miss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Miss::Surface(status) => write!(f, "surface {status:?}"),
            Miss::LogicOnly => f.write_str("logic-only pass (eframe painted nothing)"),
            Miss::Unpainted => f.write_str("unpainted pass (ui ran, no frame and no status)"),
        }
    }
}

impl fmt::Display for Action {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Action::Reconfigure => "reconfigure the surface and ask for the next frame",
            Action::RecreateSurface => "recreate the surface at the next frame",
            Action::SkipFrame => "skip the frame",
        })
    }
}

/// `yes`, `no` or `unknown`.
fn known(value: Option<bool>) -> &'static str {
    match value {
        Some(true) => "yes",
        Some(false) => "no",
        None => "unknown",
    }
}

impl fmt::Display for View {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "focused={} minimized={} occluded={} shown_by_app={}",
            known(self.focused),
            known(self.minimized),
            known(self.occluded),
            known(Some(self.shown)),
        )
    }
}

/// `; last: <miss> x<n> in a row` when there is a run.
struct Last(Option<(Miss, u64)>);

impl fmt::Display for Last {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.0 {
            Some((miss, run)) => write!(f, "; last: {miss} x{run} in a row"),
            None => Ok(()),
        }
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("render: ")?;
        match self {
            Note::FirstFrame => f.write_str("first frame drawn"),
            Note::Missed { miss, action, run } => {
                write!(f, "{miss} x{run} in a row")?;
                match action {
                    Some(action) => write!(f, "; action: {action}"),
                    None => Ok(()),
                }
            }
            Note::RunEnded { miss, run, lasted } => {
                write!(f, "run ended: {miss} x{run} in a row over {lasted:.1?}")
            }
            Note::Recovered {
                missed,
                waited,
                last,
            } => write!(
                f,
                "frame drawn again after {missed} missed passes, {waited:.1?} after the first \
                 undrawn frame{}",
                Last(*last)
            ),
            Note::Stalled {
                waiting,
                passes,
                missed,
                last,
                view,
            } => {
                write!(
                    f,
                    "no frame drawn for {waiting:.1?} although one is wanted; "
                )?;
                if *passes == 0 {
                    f.write_str("no pass of the app ran since the last drawn frame")?;
                } else {
                    write!(
                        f,
                        "{passes} passes and {missed} misses since the last drawn frame{}",
                        Last(*last)
                    )?;
                }
                match view {
                    Some(view) => write!(f, "; window {view}"),
                    None => f.write_str("; window not reported yet"),
                }
            }
            Note::ViewChanged { from, to } => match from {
                Some(from) => write!(f, "window {to} (was {from})"),
                None => write!(f, "window {to}"),
            },
            Note::Heartbeat {
                passes,
                drawn,
                over,
            } => write!(
                f,
                "{passes} passes, {drawn} frames drawn in the last {over:.1?}"
            ),
        }
    }
}

/// Writes `note` at its level, with target `dc_app::render_health`.
pub fn emit(note: &Note) {
    match note.level() {
        Level::Warn => tracing::warn!("{note}"),
        Level::Info => tracing::info!("{note}"),
        Level::Debug => tracing::debug!("{note}"),
    }
}

/// Writes the adapter the renderer chose: its name, backend, device type and driver (a GPU,
/// not a Bluetooth device: no address or name of the user's).
pub fn log_adapter(info: &wgpu::AdapterInfo) {
    tracing::info!(
        name = %info.name,
        backend = ?info.backend,
        device_type = ?info.device_type,
        driver = %info.driver,
        driver_info = %info.driver_info,
        "render: wgpu adapter"
    );
}

/// One [`RenderHealth`] shared by the frame path, the surface callback, the waker and the
/// watchdog. Each call takes the time, updates the state under the lock and writes the notes
/// after letting go of it.
#[derive(Clone, Debug, Default)]
pub struct RenderWatch(Arc<Mutex<RenderHealth>>);

impl RenderWatch {
    fn with<R>(&self, f: impl FnOnce(&mut RenderHealth) -> R) -> R {
        f(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// See [`RenderHealth::opened`].
    pub fn opened(&self) {
        self.with(RenderHealth::opened);
    }

    /// See [`RenderHealth::closed`].
    pub fn closed(&self) {
        self.with(RenderHealth::closed);
    }

    /// See [`RenderHealth::pass`].
    pub fn pass(&self, rerun: bool, view: View) {
        let notes = self.with(|h| h.pass(Instant::now(), rerun, view));
        notes.iter().for_each(emit);
    }

    /// See [`RenderHealth::repaint_due`]: the app asked to be woken `after` from now.
    pub fn repaint_due(&self, after: Duration) {
        let now = Instant::now();
        let at = now.checked_add(after).unwrap_or(now);
        self.with(|h| h.repaint_due(at));
    }

    /// See [`RenderHealth::ui`]. Returns the shape to paint over `rect` (the whole window)
    /// that tells when the frame is drawn; it draws nothing.
    pub fn ui(&self, rect: egui::Rect) -> egui::Shape {
        self.with(|h| h.ui(Instant::now()));
        egui::Shape::Callback(egui_wgpu::Callback::new_paint_callback(
            rect,
            Probe(self.clone()),
        ))
    }

    /// The renderer's surface callback got `status` and returned `action`.
    pub fn surface(&self, status: &CurrentSurfaceTexture, action: &SurfaceErrorAction) {
        let Some(status) = Status::of(status) else {
            return;
        };
        let notes = self.with(|h| h.surface(Instant::now(), status, Action::from(action)));
        notes.iter().for_each(emit);
    }

    /// See [`RenderHealth::drawn`].
    pub fn drawn(&self) {
        let notes = self.with(|h| h.drawn(Instant::now()));
        notes.iter().for_each(emit);
    }

    /// See [`RenderHealth::requested`].
    pub fn requested(&self) {
        self.with(|h| h.requested(Instant::now()));
    }

    /// See [`RenderHealth::check`].
    pub fn check(&self) {
        if let Some(note) = self.with(|h| h.check(Instant::now())) {
            emit(&note);
        }
    }

    /// Starts a thread that looks for a stall every [`WATCHDOG_TICK`], so a window whose
    /// redraws never reach the app still leaves a line. It ends once every handle is dropped.
    ///
    /// # Errors
    /// The thread could not be started.
    pub fn spawn_watchdog(&self) -> std::io::Result<()> {
        let weak: Weak<Mutex<RenderHealth>> = Arc::downgrade(&self.0);
        std::thread::Builder::new()
            .name("render-watchdog".into())
            .spawn(move || {
                loop {
                    std::thread::sleep(WATCHDOG_TICK);
                    let Some(health) = weak.upgrade() else {
                        return;
                    };
                    RenderWatch(health).check();
                }
            })
            .map(drop)
    }
}

/// An empty paint callback: egui-wgpu runs it only once it has a surface texture, while it
/// encodes the frame, so it marks the frame as drawn.
struct Probe(RenderWatch);

impl egui_wgpu::CallbackTrait for Probe {
    fn paint(
        &self,
        _info: egui::PaintCallbackInfo,
        _render_pass: &mut wgpu::RenderPass<'static>,
        _resources: &egui_wgpu::CallbackResources,
    ) {
        self.0.drawn();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown() -> View {
        View {
            focused: Some(true),
            minimized: Some(false),
            occluded: None,
            shown: true,
        }
    }

    /// First passes of their frames.
    trait NextPass {
        fn next_pass(&mut self, at: Instant, view: View) -> Vec<Note>;
    }

    impl NextPass for RenderHealth {
        fn next_pass(&mut self, at: Instant, view: View) -> Vec<Note> {
            self.pass(at, false, view)
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    fn secs(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    fn open() -> (RenderHealth, Instant) {
        let mut h = RenderHealth::default();
        h.opened();
        (h, Instant::now())
    }

    /// One pass whose frame times out and is reconfigured (what the owner's window would log if
    /// the surface were stuck).
    fn timeout_pass(h: &mut RenderHealth, at: Instant) -> Vec<Note> {
        let mut notes = h.next_pass(at, shown());
        h.ui(at);
        notes.extend(h.surface(at, Status::Timeout, Action::Reconfigure));
        notes
    }

    fn missed(notes: &[Note]) -> Vec<u64> {
        notes
            .iter()
            .filter_map(|n| match n {
                Note::Missed { run, .. } => Some(*run),
                Note::FirstFrame
                | Note::RunEnded { .. }
                | Note::Recovered { .. }
                | Note::Stalled { .. }
                | Note::ViewChanged { .. }
                | Note::Heartbeat { .. } => None,
            })
            .collect()
    }

    #[test]
    fn a_run_is_written_at_powers_of_two() {
        assert!(should_note(1, Duration::ZERO));
        assert!(should_note(2, Duration::ZERO));
        assert!(!should_note(3, ms(10)));
        assert!(should_note(4, ms(10)));
        assert!(!should_note(5, ms(10)));
        assert!(!should_note(7, ms(10)));
        assert!(should_note(8, ms(10)));
        assert!(should_note(1024, ms(10)));
        assert!(!should_note(1025, ms(10)));
    }

    #[test]
    fn a_long_run_is_written_again_every_ten_seconds() {
        assert!(!should_note(3, ms(9_999)));
        assert!(should_note(3, RUN_NOTE_EVERY));
        assert!(should_note(1001, secs(11)));
    }

    #[test]
    fn timeouts_in_a_row_are_counted() {
        let (mut h, t) = open();
        let mut notes = Vec::new();
        for i in 0..5 {
            notes.extend(timeout_pass(&mut h, t + ms(16 * i)));
        }
        assert_eq!(missed(&notes), vec![1, 2, 4]);
        assert!(notes.contains(&Note::Missed {
            miss: Miss::Surface(Status::Timeout),
            action: Some(Action::Reconfigure),
            run: 4,
        }));
    }

    #[test]
    fn a_stuck_surface_cannot_flood_the_log() {
        // 10,000 timeouts at 60 a second (about 167 s): lines at 1, 2, 4 … 8192 (14) plus at
        // most one per 10 s (17).
        let (mut h, t) = open();
        let mut lines = 0;
        for i in 0..10_000 {
            lines += timeout_pass(&mut h, t + ms(16 * i))
                .iter()
                .filter(|n| n.level() != Level::Debug)
                .count();
        }
        assert!(lines <= 14 + 17, "{lines} lines");
        assert!(lines >= 14, "{lines} lines");
    }

    #[test]
    fn a_different_miss_ends_the_run_and_starts_a_new_one() {
        let (mut h, t) = open();
        for i in 0..3 {
            timeout_pass(&mut h, t + ms(16 * i));
        }
        let at = t + ms(48);
        let mut notes = h.next_pass(at, shown());
        h.ui(at);
        notes.extend(h.surface(at, Status::Outdated, Action::Reconfigure));
        assert_eq!(
            notes,
            vec![
                Note::RunEnded {
                    miss: Miss::Surface(Status::Timeout),
                    run: 3,
                    lasted: ms(32),
                },
                Note::Missed {
                    miss: Miss::Surface(Status::Outdated),
                    action: Some(Action::Reconfigure),
                    run: 1,
                },
            ]
        );
    }

    #[test]
    fn a_run_whose_last_count_was_written_ends_quietly() {
        let (mut h, t) = open();
        for i in 0..2 {
            timeout_pass(&mut h, t + ms(16 * i));
        }
        let at = t + ms(32);
        h.next_pass(at, shown());
        h.ui(at);
        let notes = h.surface(at, Status::Lost, Action::RecreateSurface);
        assert_eq!(
            notes,
            vec![Note::Missed {
                miss: Miss::Surface(Status::Lost),
                action: Some(Action::RecreateSurface),
                run: 1,
            }]
        );
    }

    #[test]
    fn the_first_drawn_frame_is_written_once() {
        let (mut h, t) = open();
        h.next_pass(t, shown());
        h.ui(t);
        assert_eq!(h.drawn(t), vec![Note::FirstFrame]);
        h.next_pass(t + ms(16), shown());
        h.ui(t + ms(16));
        assert_eq!(h.drawn(t + ms(16)), vec![]);
    }

    #[test]
    fn a_frame_drawn_after_misses_says_how_many_and_how_long() {
        let (mut h, t) = open();
        h.next_pass(t, shown());
        h.ui(t);
        h.drawn(t);
        for i in 1..=3 {
            timeout_pass(&mut h, t + ms(100 * i));
        }
        let at = t + ms(400);
        h.next_pass(at, shown());
        h.ui(at);
        assert_eq!(
            h.drawn(at),
            vec![Note::Recovered {
                missed: 3,
                waited: ms(300),
                last: Some((Miss::Surface(Status::Timeout), 3)),
            }]
        );
        // The next good frame is quiet.
        h.next_pass(at + ms(16), shown());
        h.ui(at + ms(16));
        assert_eq!(h.drawn(at + ms(16)), vec![]);
    }

    #[test]
    fn a_ui_with_no_frame_and_no_status_is_unpainted() {
        let (mut h, t) = open();
        h.next_pass(t, shown());
        h.ui(t);
        let notes = h.next_pass(t + ms(16), shown());
        assert_eq!(
            notes,
            vec![Note::Missed {
                miss: Miss::Unpainted,
                action: None,
                run: 1,
            }]
        );
    }

    #[test]
    fn logic_with_no_ui_is_a_logic_only_pass() {
        let (mut h, t) = open();
        let hidden = View {
            minimized: Some(true),
            ..shown()
        };
        h.next_pass(t, hidden);
        let notes = h.next_pass(t + ms(16), hidden);
        assert_eq!(
            notes,
            vec![Note::Missed {
                miss: Miss::LogicOnly,
                action: None,
                run: 1,
            }]
        );
    }

    #[test]
    fn a_frame_wanted_and_not_drawn_for_five_seconds_warns_once_then_each_minute() {
        let (mut h, t) = open();
        timeout_pass(&mut h, t);
        assert_eq!(h.check(t + secs(4)), None);
        let stalled = h.check(t + secs(6));
        assert_eq!(
            stalled,
            Some(Note::Stalled {
                waiting: secs(6),
                passes: 1,
                missed: 1,
                last: Some((Miss::Surface(Status::Timeout), 1)),
                view: Some(shown()),
            })
        );
        assert_eq!(stalled.map(|n| n.level()), Some(Level::Warn));
        assert_eq!(h.check(t + secs(7)), None);
        assert_eq!(h.check(t + secs(65)), None);
        assert!(matches!(h.check(t + secs(66)), Some(Note::Stalled { .. })));
        assert_eq!(h.check(t + secs(67)), None);
    }

    #[test]
    fn a_repaint_asked_for_with_no_pass_since_is_a_stall_with_no_passes() {
        let (mut h, t) = open();
        h.next_pass(t, shown());
        h.ui(t);
        h.drawn(t);
        h.requested(t + secs(1));
        assert_eq!(h.check(t + secs(5)), None);
        assert_eq!(
            h.check(t + secs(6)),
            Some(Note::Stalled {
                waiting: secs(5),
                passes: 0,
                missed: 0,
                last: None,
                view: Some(shown()),
            })
        );
    }

    #[test]
    fn a_drawn_frame_after_a_stall_is_written_even_without_misses() {
        let (mut h, t) = open();
        h.next_pass(t, shown());
        h.ui(t);
        h.drawn(t);
        h.requested(t + secs(1));
        h.check(t + secs(7));
        h.next_pass(t + secs(8), shown());
        h.ui(t + secs(8));
        assert_eq!(
            h.drawn(t + secs(8)),
            vec![Note::Recovered {
                missed: 0,
                waited: secs(7),
                last: None,
            }]
        );
        // Drawn: nothing is wanted any more.
        assert_eq!(h.check(t + secs(30)), None);
    }

    #[test]
    fn a_drawn_frame_clears_what_was_wanted() {
        let (mut h, t) = open();
        h.requested(t);
        h.next_pass(t, shown());
        h.ui(t);
        h.drawn(t);
        assert_eq!(h.check(t + secs(30)), None);
    }

    #[test]
    fn a_minimised_or_tray_hidden_window_does_not_warn() {
        for view in [
            View {
                minimized: Some(true),
                ..shown()
            },
            View {
                shown: false,
                ..shown()
            },
        ] {
            let (mut h, t) = open();
            h.next_pass(t, view);
            h.next_pass(t + ms(16), view);
            assert_eq!(h.check(t + secs(30)), None, "{view:?}");
        }
    }

    #[test]
    fn a_closed_window_wants_nothing() {
        let (mut h, t) = open();
        timeout_pass(&mut h, t);
        h.closed();
        h.requested(t + secs(1));
        assert_eq!(h.check(t + secs(30)), None);
    }

    #[test]
    fn a_change_of_focus_or_visibility_is_written_at_debug() {
        let (mut h, t) = open();
        let notes = h.next_pass(t, shown());
        assert_eq!(
            notes,
            vec![Note::ViewChanged {
                from: None,
                to: shown()
            }]
        );
        h.ui(t);
        h.drawn(t);
        let unfocused = View {
            focused: Some(false),
            ..shown()
        };
        let notes = h.next_pass(t + ms(16), unfocused);
        assert_eq!(
            notes,
            vec![Note::ViewChanged {
                from: Some(shown()),
                to: unfocused
            }]
        );
        assert_eq!(notes.first().map(Note::level), Some(Level::Debug));
        h.ui(t + ms(16));
        h.drawn(t + ms(16));
        assert_eq!(h.next_pass(t + ms(32), unfocused), vec![]);
    }

    #[test]
    fn passes_are_summed_up_at_debug_every_thirty_seconds() {
        let (mut h, t) = open();
        let mut beats = Vec::new();
        for i in 0..=31 {
            let at = t + secs(i);
            beats.extend(
                h.next_pass(at, shown())
                    .into_iter()
                    .filter(|n| matches!(n, Note::Heartbeat { .. })),
            );
            h.ui(at);
            if i % 2 == 0 {
                h.drawn(at);
            } else {
                h.surface(at, Status::Timeout, Action::Reconfigure);
            }
        }
        assert_eq!(
            beats,
            vec![Note::Heartbeat {
                passes: 30,
                drawn: 15,
                over: secs(30),
            }]
        );
    }

    // egui runs a frame's pass twice when the first is discarded (`request_discard`); only the
    // second is painted. The first is no miss.
    #[test]
    fn a_discarded_pass_of_the_same_frame_is_no_miss() {
        let (mut h, t) = open();
        h.pass(t, false, shown());
        h.ui(t);
        assert_eq!(h.pass(t, true, shown()), vec![]);
        h.ui(t);
        assert_eq!(h.drawn(t), vec![Note::FirstFrame]);
        let notes = h.pass(t + ms(16), false, shown());
        assert_eq!(missed(&notes), Vec::<u64>::new());
    }

    // The frozen window of 2026-12-12 woke on input but drew nothing. If no pass runs at all, the
    // app's own timed wake-up still makes the stall show.
    #[test]
    fn a_timed_wake_up_with_no_pass_since_is_a_stall() {
        let (mut h, t) = open();
        h.pass(t, false, shown());
        h.ui(t);
        h.drawn(t);
        h.repaint_due(t + secs(1));
        assert_eq!(h.check(t + secs(5)), None);
        assert_eq!(
            h.check(t + secs(6)),
            Some(Note::Stalled {
                waiting: secs(5),
                passes: 0,
                missed: 0,
                last: None,
                view: Some(shown()),
            })
        );
    }

    #[test]
    fn a_pass_at_the_wake_up_clears_it() {
        let (mut h, t) = open();
        h.pass(t, false, shown());
        h.ui(t);
        h.drawn(t);
        h.repaint_due(t + secs(1));
        h.pass(t + secs(1), false, shown());
        h.ui(t + secs(1));
        h.drawn(t + secs(1));
        assert_eq!(h.check(t + secs(30)), None);
    }

    #[test]
    fn the_earliest_wake_up_counts() {
        let (mut h, t) = open();
        h.pass(t, false, shown());
        h.ui(t);
        h.drawn(t);
        h.repaint_due(t + secs(10));
        h.repaint_due(t + secs(1));
        assert!(matches!(h.check(t + secs(6)), Some(Note::Stalled { .. })));
    }

    #[test]
    fn surface_statuses_map_one_to_one() {
        assert_eq!(
            Status::of(&CurrentSurfaceTexture::Timeout),
            Some(Status::Timeout)
        );
        assert_eq!(
            Status::of(&CurrentSurfaceTexture::Outdated),
            Some(Status::Outdated)
        );
        assert_eq!(Status::of(&CurrentSurfaceTexture::Lost), Some(Status::Lost));
        assert_eq!(
            Status::of(&CurrentSurfaceTexture::Occluded),
            Some(Status::Occluded)
        );
        assert_eq!(
            Status::of(&CurrentSurfaceTexture::Validation),
            Some(Status::Validation)
        );
    }
}

/// The probe through a real wgpu renderer (the snapshot rig's).
#[cfg(all(test, feature = "snapshots"))]
mod probe_tests {
    use egui_kittest::Harness;

    use super::*;

    #[test]
    fn the_probe_marks_a_frame_drawn_when_the_renderer_draws_it() {
        let watch = RenderWatch::default();
        watch.opened();
        let mut h = Harness::builder().wgpu().build_ui({
            let watch = watch.clone();
            move |ui| {
                ui.label("x");
                ui.painter().add(watch.ui(ui.ctx().content_rect()));
            }
        });
        h.run();
        assert!(!watch.with(|h| h.drawn_any), "drawn before any render");
        assert!(h.render().is_ok());
        assert!(watch.with(|h| h.drawn_any && h.stage == Stage::Idle));
    }
}
