//! Global hot keys (`RegisterHotKey`) on a thread of their own: Windows posts `WM_HOTKEY` to the
//! queue of the thread that registered the key, so that thread runs a message loop. Other
//! threads hand it calls and wake it with a posted message; dropping [`HotKeys`] ends the loop,
//! which takes every key away. The calls are in `src/sys/hotkey.rs`; not reached by tests
//! (rule E5), the hardware checklist covers them.

use std::fmt;
#[cfg(windows)]
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
#[cfg(windows)]
use std::thread::JoinHandle;
#[cfg(windows)]
use std::time::Duration;

/// The modifier keys held with a hot key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(clippy::struct_excessive_bools, reason = "four independent keys")]
pub struct HotKeyMods {
    /// Control.
    pub ctrl: bool,
    /// Alt.
    pub alt: bool,
    /// Shift.
    pub shift: bool,
    /// The Windows key.
    pub win: bool,
}

/// Why a hot key was not registered.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum HotKeyError {
    /// Another app holds these keys (`ERROR_HOTKEY_ALREADY_REGISTERED`).
    #[error("another app already uses these keys")]
    InUse,
    /// Windows refused them, with this `HRESULT`.
    #[error("Windows refused the hot key (HRESULT 0x{0:08X})")]
    Refused(u32),
    /// The hot-key thread is not there, or did not answer in time.
    #[error("the hot-key thread did not answer")]
    NoThread,
}

/// The `VK_` code of F1; F2 to F12 follow (WinUser.h).
pub const VK_F1: u32 = 0x70;

/// Called with the number of the hot key pressed, on the hot-key thread. Must not block.
pub type OnPress = Box<dyn Fn(u32) + Send>;

/// The hot-key thread.
pub struct HotKeys {
    #[cfg(windows)]
    thread: u32,
    #[cfg(windows)]
    calls: SyncSender<Call>,
    #[cfg(windows)]
    join: Option<JoinHandle<()>>,
}

impl fmt::Debug for HotKeys {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HotKeys").finish_non_exhaustive()
    }
}

#[cfg(windows)]
type Reply = SyncSender<Result<(), HotKeyError>>;

#[cfg(windows)]
enum Call {
    Register(u32, HotKeyMods, u32, Reply),
    Unregister(u32),
}

/// How long a call waits for the hot-key thread.
#[cfg(windows)]
const WAIT: Duration = Duration::from_secs(5);

#[cfg(windows)]
impl HotKeys {
    /// Starts the thread; each press is reported to `on_press` with its number.
    ///
    /// # Errors
    /// [`HotKeyError::NoThread`] when the thread cannot be started.
    pub fn start(on_press: OnPress) -> Result<Self, HotKeyError> {
        let (calls, inbox) = sync_channel(16);
        let (ready, started) = sync_channel(1);
        let join = std::thread::Builder::new()
            .name("dc-hotkeys".to_owned())
            .spawn(move || run(&inbox, &ready, &on_press))
            .map_err(|_| HotKeyError::NoThread)?;
        let thread = started
            .recv_timeout(WAIT)
            .map_err(|_| HotKeyError::NoThread)?;
        Ok(Self {
            thread,
            calls,
            join: Some(join),
        })
    }

    /// Registers `vk` with `mods` under `number`.
    ///
    /// # Errors
    /// [`HotKeyError::InUse`] when another app holds the keys; [`HotKeyError::Refused`] for
    /// another refusal; [`HotKeyError::NoThread`] when the thread did not answer.
    pub fn register(&self, number: u32, mods: HotKeyMods, vk: u32) -> Result<(), HotKeyError> {
        let (reply, answer) = sync_channel(1);
        self.call(Call::Register(number, mods, vk, reply))?;
        match answer.recv_timeout(WAIT) {
            Ok(result) => result,
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                Err(HotKeyError::NoThread)
            }
        }
    }

    /// Takes away the hot key registered under `number`.
    pub fn unregister(&self, number: u32) {
        // A thread that is gone holds no keys: nothing is left to take away.
        let _ignored = self.call(Call::Unregister(number));
    }

    fn call(&self, call: Call) -> Result<(), HotKeyError> {
        self.calls
            .try_send(call)
            .map_err(|_| HotKeyError::NoThread)?;
        if crate::sys::hotkey::post_wake(self.thread) {
            Ok(())
        } else {
            Err(HotKeyError::NoThread)
        }
    }
}

#[cfg(windows)]
impl Drop for HotKeys {
    fn drop(&mut self) {
        if crate::sys::hotkey::post_quit(self.thread)
            && let Some(join) = self.join.take()
        {
            let _ignored = join.join();
        }
    }
}

/// The hot-key thread: makes its queue, says its id, then answers calls and reports presses
/// until told to quit; every key it registered is taken away before it ends.
#[cfg(windows)]
fn run(inbox: &Receiver<Call>, ready: &SyncSender<u32>, on_press: &OnPress) {
    use crate::sys::hotkey::{Message, make_queue, next_message, register, thread_id, unregister};
    make_queue();
    if ready.send(thread_id()).is_err() {
        return;
    }
    let mut registered = Vec::new();
    loop {
        match next_message() {
            Message::HotKey(number) => on_press(number),
            Message::Wake => {
                while let Ok(call) = inbox.try_recv() {
                    match call {
                        Call::Register(number, mods, vk, reply) => {
                            let result = register(number, mods, vk);
                            if result.is_ok() {
                                registered.push(number);
                            }
                            // The caller may have stopped waiting; then it reported a failure,
                            // so the key is taken away again.
                            if reply.try_send(result).is_err() && result.is_ok() {
                                unregister(number);
                                registered.retain(|n| *n != number);
                            }
                        }
                        Call::Unregister(number) => {
                            unregister(number);
                            registered.retain(|n| *n != number);
                        }
                    }
                }
            }
            Message::Quit => break,
            Message::Other => {}
        }
    }
    for number in registered {
        unregister(number);
    }
}
