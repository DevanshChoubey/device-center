//! A tray that lives on the app's main thread (Windows and macOS).
//!
//! `tray-icon` needs the thread that runs the window's event loop: on macOS the main thread, with
//! the loop already running, and on Windows the thread whose messages are pumped (its crate docs,
//! "Platform-specific notes", tray-icon 0.28). The desktop thread cannot own it, so it gets a
//! [`TrayProxy`], a [`TrayBackend`] that hands each request to the [`MainTray`] the app keeps on
//! its main thread and pumps from its event loop ([`MainTray::pump`]). The proxy waits a bounded
//! time for the answer to a start; nothing on the main thread ever waits for the desktop thread.

use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

use super::{
    ActionId, EventSink, IconPlace, TrayBackend, TrayEvent, TrayIcon, TrayItem, TrayModel,
};
use crate::DesktopError;
use crate::service::Wake;

/// How many requests may wait for the main thread.
const REQUESTS: usize = 16;
/// How long a start waits for the main thread to answer.
pub const START_WAIT: Duration = Duration::from_secs(5);

/// The icon itself, on the main thread. The real one is `tray-icon`'s; tests use fakes.
pub trait NativeTray {
    /// Shows the icon with `model`, or replaces what it shows; its clicks go to `sink`.
    ///
    /// # Errors
    /// [`DesktopError`] when the icon cannot be shown.
    fn show(&mut self, model: &TrayModel, sink: &EventSink) -> Result<(), DesktopError>;

    /// Takes the icon away.
    fn hide(&mut self);
}

enum Request {
    Start(TrayModel, EventSink, SyncSender<Result<(), DesktopError>>),
    Show(TrayModel),
    Stop,
}

/// The desktop thread's end: a [`TrayBackend`] that asks the [`MainTray`].
pub struct TrayProxy {
    requests: SyncSender<Request>,
    wake: Wake,
    wait: Duration,
}

/// The main thread's end: makes the icon on the first start and acts on every request.
pub struct MainTray {
    requests: Receiver<Request>,
    make: Box<dyn FnMut() -> Box<dyn NativeTray>>,
    native: Option<Box<dyn NativeTray>>,
    sink: Option<EventSink>,
}

/// A proxy and the main-thread tray it asks. `make` builds the icon (on the main thread, on the
/// first start); `wake` gets the main thread's loop to call [`MainTray::pump`]; a start waits
/// `wait` for the answer.
pub fn main_thread_tray(
    make: Box<dyn FnMut() -> Box<dyn NativeTray>>,
    wake: Wake,
    wait: Duration,
) -> (TrayProxy, MainTray) {
    let (tx, rx) = sync_channel(REQUESTS);
    (
        TrayProxy {
            requests: tx,
            wake,
            wait,
        },
        MainTray {
            requests: rx,
            make,
            native: None,
            sink: None,
        },
    )
}

impl TrayProxy {
    fn ask(&self, request: Request) -> Result<(), DesktopError> {
        match self.requests.try_send(request) {
            Ok(()) => {
                (self.wake)();
                Ok(())
            }
            Err(TrySendError::Full(_)) => Err(DesktopError::Refused(
                "the window's loop is not taking tray requests".to_owned(),
            )),
            Err(TrySendError::Disconnected(_)) => Err(DesktopError::NoService),
        }
    }
}

impl TrayBackend for TrayProxy {
    fn start(&mut self, model: TrayModel, sink: EventSink) -> Result<(), DesktopError> {
        let (reply, answer) = sync_channel(1);
        self.ask(Request::Start(model, sink, reply))?;
        match answer.recv_timeout(self.wait) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout) => Err(DesktopError::Refused(
                "the window's loop did not answer in time".to_owned(),
            )),
            Err(RecvTimeoutError::Disconnected) => Err(DesktopError::NoService),
        }
    }

    fn show(&mut self, model: TrayModel) {
        if let Err(error) = self.ask(Request::Show(model)) {
            tracing::debug!(%error, "tray update not delivered");
        }
    }

    fn stop(&mut self) {
        if let Err(error) = self.ask(Request::Stop) {
            tracing::debug!(%error, "tray stop not delivered");
        }
    }
}

impl MainTray {
    /// Acts on every waiting request. Call it on the main thread, from the event loop, each time
    /// the proxy wakes it; it never blocks.
    pub fn pump(&mut self) {
        while let Ok(request) = self.requests.try_recv() {
            match request {
                Request::Start(model, sink, reply) => {
                    let native = self.native.get_or_insert_with(&mut self.make);
                    let result = native.show(&model, &sink);
                    self.sink = Some(sink);
                    // The proxy may have stopped waiting; then the next start asks again.
                    drop(reply.try_send(result));
                }
                Request::Show(model) => {
                    if let (Some(native), Some(sink)) = (self.native.as_mut(), self.sink.as_ref())
                        && let Err(error) = native.show(&model, sink)
                    {
                        tracing::debug!(%error, "tray update failed");
                    }
                }
                Request::Stop => {
                    if let Some(mut native) = self.native.take() {
                        native.hide();
                    }
                    self.sink = None;
                }
            }
        }
    }
}

/// One line of a native menu: a [`TrayItem::Choice`] becomes one check line per option, as
/// native menus have no radio group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MenuLine {
    /// A line to click.
    Item {
        /// Its id ([`event_for`] reads it back).
        id: String,
        /// Its text.
        label: String,
        /// Whether it can be clicked.
        enabled: bool,
    },
    /// A line with a tick: one option of a choice.
    Check {
        /// Its id ([`event_for`] reads it back).
        id: String,
        /// Its text.
        label: String,
        /// Whether it can be clicked.
        enabled: bool,
        /// Whether it is the confirmed choice.
        checked: bool,
    },
    /// A line between groups.
    Separator,
}

/// The native menu's lines for `model`, top to bottom.
#[must_use]
pub fn menu_lines(model: &TrayModel) -> Vec<MenuLine> {
    let mut lines = Vec::new();
    for item in &model.items {
        match item {
            TrayItem::Action {
                label,
                action,
                enabled,
            } => lines.push(MenuLine::Item {
                id: format!("a{}", action.0),
                label: label.clone(),
                enabled: *enabled,
            }),
            TrayItem::Choice {
                options,
                selected,
                enabled,
                action,
            } => {
                for (i, label) in options.iter().enumerate() {
                    lines.push(MenuLine::Check {
                        id: format!("c{}.{i}", action.0),
                        label: label.clone(),
                        enabled: *enabled,
                        checked: *selected == Some(i),
                    });
                }
            }
            TrayItem::Separator => lines.push(MenuLine::Separator),
        }
    }
    lines
}

/// The longest hover text Windows shows, in UTF-16 units (`NOTIFYICONDATAW.szTip` holds 128 with its
/// closing zero).
const TOOLTIP_UNITS: usize = 127;

/// The hover text of `model`: its lines, or the title without any. Whole lines only, as many as
/// Windows shows; a first line that is too long alone ends in "…".
#[must_use]
pub fn tooltip(model: &TrayModel) -> String {
    let units = |text: &str| text.encode_utf16().count();
    let mut out = String::new();
    for line in &model.hover {
        let sep = if out.is_empty() { "" } else { "\n" };
        let room = TOOLTIP_UNITS
            .saturating_sub(units(&out))
            .saturating_sub(sep.len());
        if units(line) <= room {
            out.push_str(sep);
            out.push_str(line);
        } else if out.is_empty() {
            return cut(line);
        } else {
            break;
        }
    }
    if out.is_empty() {
        return model.title.clone();
    }
    out
}

/// `line` cut to [`TOOLTIP_UNITS`], in its middle: the level is at its end.
fn cut(line: &str) -> String {
    const END: usize = 24;
    let chars: Vec<char> = line.chars().collect();
    let tail: String = chars.iter().skip(chars.len().saturating_sub(END)).collect();
    let mut room = TOOLTIP_UNITS
        .saturating_sub(tail.encode_utf16().count())
        .saturating_sub(1);
    let mut head = String::new();
    for c in chars {
        let Some(left) = room.checked_sub(c.len_utf16()) else {
            break;
        };
        room = left;
        head.push(c);
    }
    format!("{head}\u{2026}{tail}")
}

/// The icon's place from the `(x, y)` and `(width, height)` the system gives, in physical pixels.
#[must_use]
pub fn icon_place(at: (f64, f64), size: (u32, u32)) -> IconPlace {
    let length = |v: u32| i32::try_from(v).unwrap_or(i32::MAX);
    IconPlace {
        x: whole(at.0),
        y: whole(at.1),
        width: length(size.0),
        height: length(size.1),
    }
}

/// `v` as a whole number of pixels, cut to what an `i32` holds; not a number is 0.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a float cast to an integer saturates, and pixels are whole"
)]
fn whole(v: f64) -> i32 {
    v as i32
}

/// The event a click on the line with `id` stands for; `None` for an id [`menu_lines`] never
/// made.
#[must_use]
pub fn event_for(id: &str) -> Option<TrayEvent> {
    if let Some(n) = id.strip_prefix('a') {
        return n.parse().ok().map(|n| TrayEvent::Action(ActionId(n)));
    }
    let (n, i) = id.strip_prefix('c')?.split_once('.')?;
    Some(TrayEvent::Choose(
        ActionId(n.parse().ok()?),
        i.parse().ok()?,
    ))
}

/// The icon's pixels as RGBA, from ARGB32 in network byte order; `None` when the size does not
/// match the pixels.
#[must_use]
pub fn rgba_of(icon: &TrayIcon) -> Option<(Vec<u8>, u32, u32)> {
    let width = u32::try_from(icon.width).ok()?;
    let height = u32::try_from(icon.height).ok()?;
    let pixels = usize::try_from(width.checked_mul(height)?).ok()?;
    if icon.argb.len() != pixels.checked_mul(4)? {
        return None;
    }
    let rgba = icon
        .argb
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|[a, r, g, b]| [*r, *g, *b, *a])
        .collect();
    Some((rgba, width, height))
}

#[cfg(test)]
mod tests;
