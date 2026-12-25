//! `NSWorkspace`: the frontmost application and the notification that another one was activated.

use std::fmt;
use std::ptr::NonNull;

use block2::RcBlock;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObjectProtocol, ProtocolObject};
use objc2_app_kit::{NSWorkspace, NSWorkspaceDidActivateApplicationNotification};
use objc2_foundation::NSNotification;

use crate::front::{NoFront, OnFront, bundle_name};

/// The watch; dropping it ends it. Made and dropped on the app's main thread, whose run loop delivers the
/// notifications.
pub struct Watch(Retained<ProtocolObject<dyn NSObjectProtocol>>);

impl fmt::Debug for Watch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Watch").finish_non_exhaustive()
    }
}

impl Watch {
    /// Starts it. The program that is in front now is reported first.
    ///
    /// # Errors
    /// [`NoFront`] when this is not the main thread.
    pub fn start(on_front: OnFront) -> Result<Self, NoFront> {
        MainThreadMarker::new().ok_or(NoFront)?;
        tell(&on_front);
        // The notification has the application in it; asking again is the same, and one way for both.
        let changed = RcBlock::new(move |_: NonNull<NSNotification>| tell(&on_front));
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        // SAFETY: the name is a constant of AppKit. No object and no queue: the block runs on the thread that posts,
        // which for NSWorkspace's own notifications is the main thread, where it was made. The center keeps a copy of
        // the block until the observer is removed.
        let observer = unsafe {
            center.addObserverForName_object_queue_usingBlock(
                Some(NSWorkspaceDidActivateApplicationNotification),
                None,
                None,
                &changed,
            )
        };
        Ok(Self(observer))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        let center = NSWorkspace::sharedWorkspace().notificationCenter();
        let observer: &AnyObject = self.0.as_ref();
        // SAFETY: the observer is what the same center gave out in `start`, and is removed once.
        unsafe { center.removeObserver(observer) };
    }
}

fn tell(on_front: &OnFront) {
    let Some(program) = NSWorkspace::sharedWorkspace().frontmostApplication() else {
        return;
    };
    let last_part = program.bundleURL().and_then(|url| url.lastPathComponent());
    let name = last_part.or_else(|| program.localizedName());
    if let Some(name) = name.map(|n| n.to_string()).as_deref().and_then(bundle_name) {
        on_front(name);
    }
}
