//! A foreground, send-only keyboard picture. The file lock reserves this screen across clients.
//! Each report also takes the normal keyboard turn. Neither the timer nor the screen lock stops
//! unrelated devices from reporting. Cleanup uses the original open handle, never a replacement.

use std::fs::{File, TryLockError};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, PoisonError, Weak};
use std::time::{Duration, Instant};

use dc_core::{Clock, DeviceId, Timestamp};
use dc_protocol::input::{Frame, find, unread};
use dc_transport::input::{HidError, InputLink, Interface};

use super::keys::refused;
use super::more::More;
use super::picture::Picture;
use super::turns::{AGAIN, LONG_PATIENCE};
use super::{InputDevices, InputSnapshot, InputState, Order, Shared, Worker};
use crate::ticket::Completer;
use crate::{ApiError, Ticket};

/// Time before Device Center asks the keyboard to resume its own display.
pub const SCREEN_SECONDS: u64 = 30;
const DURATION: Duration = Duration::from_secs(SCREEN_SECONDS);
const UNSUPPORTED: &str =
    "This keyboard cannot receive pictures here. Check its model and USB cable.";
const REPORTS: &str = "The USB interface does not support the required screen reports. Check the keyboard model and its firmware.";
const ACCESS: &str =
    "The keyboard screen cannot be opened. Check USB access and close any other keyboard software.";
const LOCK: &str =
    "Device Center could not reserve the screen. Check that its data folder is writable.";
const BUSY: &str = "Another Device Center is using this screen. Stop that preview first.";
const CANCELLED: &str = "The preview was cancelled before the picture was sent.";
const RELEASE: &str = "The keyboard may still show the picture. Reconnect its USB cable, then ask it to show its own screen again.";
const INTERRUPTED: &str = "The picture transfer failed. A request to resume the keyboard's own display was sent, but the result cannot be checked.";

/// A picture may have reached the keyboard, and even the cleanup request failed.
pub const SCREEN_TRANSFER_FAILED: &str = "The picture transfer failed and the request to resume the keyboard’s own display also failed. Reconnect the USB cable, then ask it to show its own screen again.";

/// Whether a failed picture send also failed to return control to the keyboard.
#[must_use]
pub fn screen_may_need_release(error: &ApiError) -> bool {
    *error == refused(SCREEN_TRANSFER_FAILED)
}

/// Whether pictures are supported on this model over its current connection.
/// The firmware and the USB interface are checked again when sending.
#[must_use]
pub fn has_screen(snapshot: &InputSnapshot) -> bool {
    let (vendor, product) = snapshot.ids;
    snapshot.by_cable
        && !snapshot.by_bluetooth
        && find(vendor, product).is_some_and(unread::has_screen)
}

/// A temporary request, never the contents of the display. Dropping it stops the preview.
pub struct ScreenPreview {
    /// When the picture was sent. This keyboard cannot confirm that it displayed it.
    pub sent: Ticket<Timestamp>,
    /// After a successful send, whether the request to resume the keyboard's own display
    /// went out. Neither request has a readback.
    pub release: Ticket<()>,
    cancel: Cancel,
}

struct Cancel {
    stop: Arc<AtomicBool>,
    orders: Weak<SyncSender<Order>>,
}

impl Cancel {
    fn stop(&self) {
        if !self.stop.swap(true, Ordering::Relaxed)
            && let Some(orders) = self.orders.upgrade()
        {
            // A full queue already wakes the worker. The flag remains set either way.
            let _ = orders.try_send(Order::WakeScreen);
        }
    }
}

impl Drop for Cancel {
    fn drop(&mut self) {
        self.stop();
    }
}

impl ScreenPreview {
    /// Cancel a queued picture or ask the keyboard to resume its own display immediately.
    pub fn stop(&self) {
        self.cancel.stop();
    }
}

pub(super) struct Request {
    id: DeviceId,
    picture: Picture,
    stop: Arc<AtomicBool>,
    sent: Completer<Timestamp>,
    release: Completer<()>,
}

impl Request {
    pub(super) fn refuse(self, shared: &Shared, error: ApiError) {
        shared.changing().remove(&self.id);
        self.sent.complete(Err(error.clone()));
        self.release.complete(Err(error));
    }
}

impl InputDevices {
    /// Send the selected PNG once. Keep the returned handle until finished. The worker returns
    /// the screen to firmware on cancellation, after [`SCREEN_SECONDS`] or on normal shutdown.
    /// Only the act of sending can be reported.
    #[must_use]
    pub fn send_picture(&self, id: DeviceId, picture: Picture) -> ScreenPreview {
        let (sent, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        let (release, released) = Ticket::pending(Arc::clone(&self.shared.repaint));
        let cancel = Cancel {
            stop: Arc::default(),
            orders: self.orders.as_ref().map_or_else(Weak::new, Arc::downgrade),
        };
        if self.shared.changing().insert(id) {
            self.order(Order::More(More::Preview(Box::new(Request {
                id,
                picture,
                stop: Arc::clone(&cancel.stop),
                sent: done,
                release: released,
            }))));
        } else {
            done.complete(Err(ApiError::WritePending));
            released.complete(Err(ApiError::WritePending));
        }
        ScreenPreview {
            sent,
            release,
            cancel,
        }
    }

    /// Send a single request for the keyboard's own display after an interrupted preview.
    /// Success means the request went out. The keyboard cannot confirm its display.
    #[must_use]
    pub fn release_screen(&self, id: DeviceId) -> Ticket<()> {
        if !self.shared.changing().insert(id) {
            return Ticket::refused(ApiError::WritePending);
        }
        let (ticket, done) = Ticket::pending(Arc::clone(&self.shared.repaint));
        self.order(Order::More(More::Release { id, done }));
        ticket
    }
}

struct Screen {
    interface: Interface,
    link: Box<dyn InputLink>,
    release: Frame,
    _lock: File,
}

impl Worker {
    // An optional report can fail independently of normal key reads. Only a
    // genuine disconnect invalidates other readings from the same interface.
    fn screen_loss(&mut self, screen: &Screen, error: &HidError) {
        if matches!(error, HidError::Unplugged)
            && let Some(known) = self
                .known
                .iter_mut()
                .find(|k| k.plugged && k.interface == screen.interface)
        {
            known.unplug(&self.shared, &self.clock);
        }
    }

    fn release(&mut self, mut screen: Screen) -> Result<(), ApiError> {
        screen.link.send(&screen.release).map_err(|error| {
            self.screen_loss(&screen, &error);
            refused(RELEASE)
        })
    }
}

pub(super) struct Running {
    screen: Screen,
    waiting: Option<Instant>,
    sent_at: Timestamp,
    began: Instant,
    stop: Arc<AtomicBool>,
    release: Completer<()>,
}

impl Running {
    fn left(&self, clock: &Clock) -> Duration {
        if let Some(start) = self.waiting {
            return AGAIN.min(LONG_PATIENCE.saturating_sub(start.elapsed()));
        }
        // A clock adjustment must never prolong a preview. The clock also accounts for
        // suspend on platforms whose monotonic timer stops during sleep.
        let ms = clock
            .now()
            .as_millis()
            .saturating_sub(self.sent_at.as_millis());
        let elapsed = Duration::from_millis(u64::try_from(ms).unwrap_or_default());
        DURATION.saturating_sub(elapsed.max(self.began.elapsed()))
    }
}

impl Shared {
    fn reserve_screen(&self, id: DeviceId) -> Result<File, ApiError> {
        let turns = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        let path = turns
            .as_ref()
            .ok_or_else(|| refused(LOCK))?
            .with_file_name(format!("screen-{id}.lock"));
        drop(turns);
        let file = File::options()
            .create(true)
            .write(true)
            .truncate(false)
            .open(path)
            .map_err(|_| refused(LOCK))?;
        file.try_lock().map_err(|error| match error {
            TryLockError::WouldBlock => refused(BUSY),
            TryLockError::Error(_) => refused(LOCK),
        })?;
        Ok(file)
    }
}

impl Worker {
    fn open_screen(&mut self, id: DeviceId) -> Result<Screen, ApiError> {
        // Fail closed if the shared keyboard turn cannot be taken, even for a model
        // whose battery may be read without it.
        self.turn = Some(self.shared.turn()?);
        self.shared.no_other_trial_on(id)?;
        let (desk, known) = self.at(id)?;
        let (_, snapshot) = known.find(id).ok_or(ApiError::DeviceUnknown)?;
        let interface = &known.interface;
        let model = interface.model;
        if !has_screen(snapshot)
            || known.twins
            || snapshot.ids != interface.ids
            || find(interface.ids.0, interface.ids.1) != Some(model)
        {
            return Err(refused(UNSUPPORTED));
        }
        let lock = desk.shared.reserve_screen(id)?;
        desk.awake(known, id)?;
        let mut here = desk.bus.interfaces().map_err(|_| refused(ACCESS))?;
        here.retain(|i| i.identity == known.interface.identity);
        if here.is_empty() {
            known.unplug(desk.shared, desk.clock);
            return Err(ApiError::NotConnected);
        }
        if here.as_slice() != std::slice::from_ref(&known.interface) {
            return Err(refused(REPORTS));
        }
        let link = desk
            .bus
            .open_screen(&known.interface)
            .map_err(|error| match error {
                HidError::Unplugged => {
                    known.unplug(desk.shared, desk.clock);
                    ApiError::NotConnected
                }
                HidError::NotTheListedInterface | HidError::NotOnThisPlatform => refused(REPORTS),
                HidError::PermissionDenied | HidError::Os(_) => refused(ACCESS),
            })?;
        unread::can_show(model, link.firmware()).map_err(refused)?;
        let release =
            unread::screen(model, link.firmware(), None).ok_or_else(|| refused(UNSUPPORTED))?;
        if desk.stopping() {
            return Err(ApiError::Shutdown);
        }
        Ok(Screen {
            interface: known.interface.clone(),
            link,
            release,
            _lock: lock,
        })
    }

    pub(super) fn release_screen(&mut self, id: DeviceId) -> Result<(), ApiError> {
        let screen = self.open_screen(id)?;
        self.release(screen)
    }

    fn send_picture(&mut self, request: &Request) -> Result<Screen, ApiError> {
        if request.stop.load(Ordering::Relaxed) {
            return Err(refused(CANCELLED));
        }
        let mut screen = self.open_screen(request.id)?;
        let picture = unread::screen(
            screen.interface.model,
            screen.link.firmware(),
            Some(request.picture.as_bytes()),
        )
        .ok_or_else(|| refused(UNSUPPORTED))?;
        if self.shared.stop.load(Ordering::Relaxed) || request.stop.load(Ordering::Relaxed) {
            return Err(refused(CANCELLED));
        }
        if let Err(error) = screen.link.send(&picture) {
            // The transfer may have reached the keyboard. Only send the release, never retry.
            self.screen_loss(&screen, &error);
            self.release(screen)
                .map_err(|_| refused(SCREEN_TRANSFER_FAILED))?;
            return Err(refused(INTERRUPTED));
        }
        Ok(screen)
    }

    pub(super) fn show_picture(&mut self, request: Request) {
        match self.send_picture(&request) {
            Err(error) => request.refuse(&self.shared, error),
            Ok(screen) => {
                let sent_at = self.clock.now();
                self.screens.insert(
                    request.id,
                    Running {
                        screen,
                        waiting: None,
                        sent_at,
                        began: Instant::now(),
                        stop: request.stop,
                        release: request.release,
                    },
                );
                request.sent.complete(Ok(sent_at));
            }
        }
    }

    pub(super) fn screen_left(&self) -> Option<Duration> {
        self.screens
            .values()
            .map(|running| running.left(&self.clock))
            .min()
    }

    pub(super) fn end_screens(&mut self, all: bool) {
        self.release_due(all);
        // On shutdown or when switching to passive there is no next iteration
        // with permission to write. The same deadline bounds all pending cleanup.
        while all && !self.screens.is_empty() {
            std::thread::sleep(AGAIN);
            self.release_due(true);
        }
    }

    fn release_due(&mut self, all: bool) {
        let due: Vec<_> = self
            .screens
            .extract_if(.., |id, running| {
                all || running.waiting.is_some()
                    || running.stop.load(Ordering::Relaxed)
                    || running.left(&self.clock).is_zero()
                    || !self.known.iter().any(|k| {
                        k.plugged
                            && k.find(*id)
                                .is_some_and(|(_, snapshot)| snapshot.state == InputState::On)
                    })
            })
            .collect();
        for (id, mut running) in due {
            let result = match self.shared.cleanup_turn() {
                Ok(Some(_turn)) => self.release(running.screen),
                Ok(None)
                    if running.waiting.get_or_insert_with(Instant::now).elapsed()
                        < LONG_PATIENCE =>
                {
                    // Retain the original handle and the per-keyboard lock. Only
                    // lock acquisition is retried. The release itself is sent once.
                    self.screens.insert(id, running);
                    continue;
                }
                Ok(None) | Err(_) => Err(refused(RELEASE)),
            };
            self.shared.changing().remove(&id);
            running.release.complete(result);
        }
    }
}
