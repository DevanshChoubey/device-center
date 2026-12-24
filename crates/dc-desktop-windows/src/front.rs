//! The program in front, reported each time another one comes there: `EVENT_SYSTEM_FOREGROUND`, on a thread of its own,
//! as its events come through that thread's message loop. The calls are in `src/sys/front.rs`; not reached by tests
//! (rule E5), the hardware checklist covers them.
//!
//! A program is named by its file, as in "blender.exe", without the folder. An app from the Microsoft Store that is
//! drawn in a frame of Windows is `ApplicationFrameHost.exe`, like every other such app.

#[cfg(windows)]
use std::fmt;
#[cfg(windows)]
use std::sync::mpsc::{SyncSender, sync_channel};
#[cfg(windows)]
use std::thread::JoinHandle;
#[cfg(windows)]
use std::time::Duration;

/// The file name in the full path of a program.
#[must_use]
pub fn file_name(path: &str) -> Option<&str> {
    path.rsplit('\\').next().filter(|name| !name.is_empty())
}

/// Called with the name of the program, on the watch's thread. Must not block.
pub type OnFront = Box<dyn Fn(&str) + Send>;

/// Windows did not start telling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("Windows does not say which program is in front")]
pub struct NoFront;

/// The watch; dropping it ends it.
#[cfg(windows)]
pub struct Watch {
    thread: u32,
    join: Option<JoinHandle<()>>,
}

#[cfg(windows)]
impl fmt::Debug for Watch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Watch").finish_non_exhaustive()
    }
}

/// How long the start waits for the thread: the window waits for it.
#[cfg(windows)]
const WAIT: Duration = Duration::from_millis(200);

#[cfg(windows)]
impl Watch {
    /// Starts the thread. The program that is in front now is reported first.
    ///
    /// # Errors
    /// [`NoFront`] when the thread or the hook cannot be made.
    pub fn start(on_front: OnFront) -> Result<Self, NoFront> {
        let (ready, started) = sync_channel(1);
        let join = std::thread::Builder::new()
            .name("dc-front".to_owned())
            .spawn(move || run(&ready, &on_front))
            .map_err(|_| NoFront)?;
        let thread = started
            .recv_timeout(WAIT)
            .map_err(|_| NoFront)?
            .ok_or(NoFront)?;
        Ok(Self {
            thread,
            join: Some(join),
        })
    }
}

#[cfg(windows)]
impl Drop for Watch {
    fn drop(&mut self) {
        if crate::sys::hotkey::post_quit(self.thread)
            && let Some(join) = self.join.take()
        {
            let _ignored = join.join();
        }
    }
}

/// The thread: says its id once the hook is there, then the program in front after each event.
#[cfg(windows)]
fn run(ready: &SyncSender<Option<u32>>, on_front: &OnFront) {
    use crate::sys::front::{Hook, program_in_front};
    use crate::sys::hotkey::{Message, make_queue, next_message, thread_id};

    make_queue();
    let Some(_hook) = Hook::new() else {
        let _gone = ready.send(None);
        return;
    };
    let _gone = ready.send(Some(thread_id()));
    let tell = || {
        let path = program_in_front();
        if let Some(name) = path.as_deref().and_then(file_name) {
            on_front(name);
        }
    };
    tell();
    loop {
        match next_message() {
            Message::Wake => tell(),
            Message::Quit => return,
            Message::HotKey(_) | Message::Other => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_file_name_is_left_of_a_path() {
        let path = r"C:\Users\somebody\Games\quake.exe";
        assert_eq!(file_name(path), Some("quake.exe"));
        assert_eq!(file_name("quake.exe"), Some("quake.exe"));
        assert_eq!(file_name(r"C:\Games\"), None);
        assert_eq!(file_name(""), None);
    }
}
