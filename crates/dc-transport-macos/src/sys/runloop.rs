//! The `dc-iobluetooth` thread: a run loop that drains the job bridge in a perform callback.

use super::waker::Waker;
use crate::bridge::{Bridge, BridgeQueue, LoopAction};
use crate::error::MacError;
use crate::host::RunLoopHost;
use crate::inbox::{ChannelNote, Inbox};
use objc2::rc::autoreleasepool;
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopSource, CFRunLoopSourceContext, kCFRunLoopCommonModes,
    kCFRunLoopDefaultMode,
};
use objc2_foundation::{NSDate, NSDefaultRunLoopMode, NSRunLoop};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use tokio::sync::oneshot;

/// Most jobs one perform callback runs before it re-signals (M2 review m1).
const DRAIN_CAP: usize = 64;

/// A unit of work that runs on the run-loop thread.
pub(crate) type Job = Box<dyn FnOnce() + Send + 'static>;

/// What the perform callback reaches through the source's `info` pointer. Only the run-loop
/// thread touches it.
struct State {
    queue: BridgeQueue<Job>,
    waker: Arc<OnceLock<Waker>>,
    /// Set when the loop must end; `NSRunLoop` has no `stop`, so its loop polls this.
    stopped: Arc<AtomicBool>,
}

thread_local! {
    /// The thread's own waker, so a job can ask for another turn (set by `thread_main`).
    static SELF_WAKER: std::cell::RefCell<Option<Arc<OnceLock<Waker>>>> =
        const { std::cell::RefCell::new(None) };
    /// Where this thread's callbacks leave their notes (set by `thread_main`).
    static INBOX: std::cell::RefCell<Option<Arc<Inbox>>> = const { std::cell::RefCell::new(None) };
}

/// The calling (run-loop) thread's inbox, for an object IOBluetooth will call back. `None` off
/// that thread.
pub(super) fn inbox() -> Option<Arc<Inbox>> {
    INBOX.with(|slot| slot.try_borrow().ok().and_then(|s| s.clone()))
}

/// Releases `object` on the main thread, where IOBluetooth delivers its callbacks, so it is never
/// freed while one of its own callbacks runs there: the release waits behind that callback.
///
/// If the main thread runs no run loop the object is never released. A leak is safe where a
/// use-after-free is not (review C1).
pub(super) fn release_on_main<T: 'static>(object: T) {
    let Some(main) = CFRunLoop::main() else {
        std::mem::forget(object);
        return;
    };
    let slot = std::cell::Cell::new(Some(object));
    let block = block2::RcBlock::new(move || drop(slot.take()));
    // SAFETY: reading the extern static `kCFRunLoopCommonModes`, which is always initialised.
    let modes = unsafe { kCFRunLoopCommonModes };
    // SAFETY: Apple documents the Core Foundation run-loop functions as callable from any thread
    // (see `waker.rs`); `modes` is the common-modes constant, a `CFString` as the call expects;
    // the block is live and copied by the call. It runs once, on the main thread.
    unsafe { main.perform_block(modes.map(|m| &**m), Some(&block)) };
    main.wake_up();
}

/// Asks the run loop of the calling (run-loop) thread for another turn.
pub(super) fn wake_self() {
    SELF_WAKER.with(|slot| {
        if let Ok(slot) = slot.try_borrow()
            && let Some(waker) = slot.as_ref().and_then(|w| w.get())
        {
            waker.wake();
        }
    });
}

/// Asks the run loop of the calling (run-loop) thread for a turn after `delay`, from a short-lived
/// helper thread (no timer needs floating-point dates). The wake is safe after the loop ended.
pub(super) fn wake_after(delay: std::time::Duration) {
    let slot = SELF_WAKER.with(|slot| slot.try_borrow().ok().and_then(|s| s.clone()));
    let Some(slot) = slot else {
        return;
    };
    let spawned = std::thread::Builder::new()
        .name("dc-iobluetooth-timer".to_owned())
        .spawn(move || {
            std::thread::sleep(delay);
            if let Some(waker) = slot.get() {
                waker.wake();
            }
        });
    if let Err(error) = spawned {
        tracing::debug!(error = ?error.kind(), "could not start the wake timer");
    }
}

/// Starts the `dc-iobluetooth` thread and returns a bridge to it and its join handle.
///
/// # Errors
/// `Stopped` when the thread could not start or ended before it was ready.
pub(crate) async fn spawn(
    host: RunLoopHost,
) -> Result<(Bridge<Job>, std::thread::JoinHandle<()>), MacError> {
    let (ready_tx, ready_rx) = oneshot::channel::<Bridge<Job>>();
    let handle = std::thread::Builder::new()
        .name("dc-iobluetooth".to_owned())
        .spawn(move || thread_main(host, ready_tx))
        .map_err(|_| MacError::Stopped)?;
    // Awaited, not a blocking recv: the caller's timeout must still fire (review I6).
    let bridge = ready_rx.await.map_err(|_| MacError::Stopped)?;
    Ok((bridge, handle))
}

fn thread_main(host: RunLoopHost, ready: oneshot::Sender<Bridge<Job>>) {
    let slot: Arc<OnceLock<Waker>> = Arc::new(OnceLock::new());
    let for_wake = Arc::clone(&slot);
    let (bridge, queue) = Bridge::<Job>::new(Arc::new(move || {
        if let Some(waker) = for_wake.get() {
            waker.wake();
        }
    }));
    SELF_WAKER.with(|cell| {
        if let Ok(mut cell) = cell.try_borrow_mut() {
            *cell = Some(Arc::clone(&slot));
        }
    });
    let for_inbox = Arc::clone(&slot);
    // Safe after the thread ended: signalling an invalidated source does nothing (`waker.rs`).
    let inbox = Arc::new(Inbox::new(Arc::new(move || {
        if let Some(waker) = for_inbox.get() {
            waker.wake();
        }
    })));
    INBOX.with(|cell| {
        if let Ok(mut cell) = cell.try_borrow_mut() {
            *cell = Some(inbox);
        }
    });
    let stopped = Arc::new(AtomicBool::new(false));
    let state = Box::into_raw(Box::new(State {
        queue,
        waker: Arc::clone(&slot),
        stopped: Arc::clone(&stopped),
    }));
    let Some(run_loop) = CFRunLoop::current() else {
        free_state(state);
        return;
    };
    let mut context = CFRunLoopSourceContext {
        version: 0,
        info: state.cast::<c_void>(),
        retain: None,
        release: None,
        copyDescription: None,
        equal: None,
        hash: None,
        schedule: None,
        cancel: None,
        perform: Some(perform),
    };
    // SAFETY: a null allocator selects the default one (the binding takes `None`); `context` is a
    // valid, initialised struct that CFRunLoopSourceCreate copies; `info` outlives the source
    // because it is freed only after `invalidate` below.
    let source = unsafe { CFRunLoopSource::new(None, 0, &raw mut context) };
    let Some(source) = source else {
        free_state(state);
        return;
    };
    // SAFETY: reading the extern static `kCFRunLoopDefaultMode`, which is always initialised.
    let mode = unsafe { kCFRunLoopDefaultMode };
    run_loop.add_source(Some(&source), mode);
    let source_for_invalidate: CFRetained<CFRunLoopSource> = source.clone();
    if slot.set(Waker::new(run_loop, source)).is_err() || ready.send(bridge).is_err() {
        source_for_invalidate.invalidate();
        free_state(state);
        return;
    }
    match host {
        RunLoopHost::CfRunLoop => CFRunLoop::run(),
        RunLoopHost::NsRunLoopDefaultMode => {
            let ns = NSRunLoop::currentRunLoop();
            // SAFETY: reading the extern static `NSDefaultRunLoopMode`, always initialised.
            let mode = unsafe { NSDefaultRunLoopMode };
            while !stopped.load(Ordering::Acquire) {
                autoreleasepool(|_| {
                    // The loop re-checks `stopped` whenever a source fires.
                    // `false` means the mode has no sources: stop rather than spin.
                    if !ns.runMode_beforeDate(mode, &NSDate::distantFuture()) {
                        stopped.store(true, Ordering::Release);
                    }
                });
            }
        }
    }
    autoreleasepool(|_| super::notify::shutdown());
    source_for_invalidate.invalidate();
    free_state(state);
}

/// Acts on what IOBluetooth's callbacks recorded since the last turn, on this thread.
fn drain_inbox() {
    let Some(inbox) = inbox() else {
        return;
    };
    let pending = inbox.take();
    for (id, note) in pending.channels {
        match note {
            ChannelNote::Closed => super::open::forget_closed(id),
            ChannelNote::Broken => super::open::teardown(id),
        }
    }
    for (addr, note) in pending.links {
        for (connected, paired) in note.steps() {
            super::notify::on_link(addr, connected, paired);
        }
    }
    for (addr, note) in pending.sdp {
        super::notify::on_sdp_complete(addr, note);
    }
}

fn free_state(state: *mut State) {
    // SAFETY: `state` came from `Box::into_raw` in `thread_main`, the source that held it is
    // invalidated or never created, and no callback runs after the loop returned.
    drop(unsafe { Box::from_raw(state) });
}

/// The source's perform callback: drains up to the cap, re-signals if jobs may remain, and stops
/// the loop once every bridge is gone.
extern "C-unwind" fn perform(info: *mut c_void) {
    // SAFETY: `info` is the `State` pointer from `thread_main`, valid until the loop returns, and
    // only this thread dereferences it.
    let state = unsafe { &*info.cast::<State>() };
    // M2b review m8: a nested run of the loop can swallow `CFRunLoopStop`, which ends only the
    // innermost run. Once stopped, every later callback runs no job, stops its run and wakes the
    // source again, so each nesting level gets its turn (`LoopAction`).
    let stopped = state.stopped.load(Ordering::Acquire);
    let action = if stopped {
        LoopAction::ALREADY_STOPPED
    } else {
        let step = autoreleasepool(|_| {
            // What the callbacks recorded first, then the sweeps: free retired objects, close
            // dead links.
            drain_inbox();
            super::open::on_turn();
            super::notify::on_turn();
            super::link::on_turn();
            state.queue.perform_step(DRAIN_CAP, |job| {
                // A job that ran the loop and stopped it ends the queue: the jobs behind it are
                // dropped, so their callers see `Stopped`, not a run on a stopping thread.
                if !state.stopped.load(Ordering::Acquire) {
                    job();
                }
            })
        });
        LoopAction::after(step)
    };
    if action.mark_stopped {
        // A panicking job also ends the loop: `thread_main` then frees the state, which drops
        // the queue, so later sends and pending answers are `Stopped`.
        state.stopped.store(true, Ordering::Release);
    }
    if action.stop
        && let Some(run_loop) = CFRunLoop::current()
    {
        run_loop.stop();
    }
    if action.wake
        && let Some(waker) = state.waker.get()
    {
        waker.wake();
    }
}
