//! The program in front of Plasma on Wayland: `KWin` offers it to its own scripts only, so it is given one of a few
//! lines, which calls an object of ours on the session bus. `KWin` forgets it when the watch ends, or when it ends.
//!
//! derived-doc: `workspace.windowActivated` and `activeWindow` (Plasma 6), `clientActivated` and `activeClient`
//! (Plasma 5), `resourceClass` and `callDBus`: <https://develop.kde.org/docs/plasma/kwin/api/>, read 2026-12-24.
//! `loadScript`, `unloadScript` and `start` of `org.kde.kwin.Scripting`: `KWin`'s own D-Bus introspection. Tried on
//! `kwin_wayland --virtual` (`docs/research/program-in-front.md`).

use std::io::Write as _;
use std::os::fd::AsFd as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use rustix::pipe::{PipeFlags, pipe_with};
use zbus::names::OwnedUniqueName;

use super::linux::{End, Stop, Woke};
use super::{FrontState, Sink};
use crate::bus::{Connection, Proxy, Which, error_name};

const KWIN: &str = "org.kde.KWin";
const DBUS: &str = "org.freedesktop.DBus";
const DBUS_PATH: &str = "/org/freedesktop/DBus";
const SCRIPTING: &str = "org.kde.kwin.Scripting";
/// What the script is called in `KWin`, so that one of a run that crashed is replaced.
const NAME: &str = "device-center-front";
const OURS: &str = "/Front";
/// A call that hangs gives up after this; the script has as long to say its first word.
const TIMEOUT: Duration = Duration::from_secs(5);

/// The script. `%1` is our address on the bus.
const SCRIPT: &str = r#"const tell = (w) => callDBus("%1", "/Front", "device_center.Front", "InFront", w ? String(w.resourceClass) : "");
const changes = workspace.windowActivated || workspace.clientActivated;
changes.connect(tell);
tell(workspace.activeWindow || workspace.activeClient);
"#;

pub(super) fn run(sink: &Sink, stop: &Stop) -> End {
    match follow(sink, stop) {
        Ok(end) => end,
        Err(error) => {
            // The error's text can have a path with the person's name in it.
            let refused = error_name(&error);
            tracing::debug!(refused, "KWin did not take the script");
            End::Lost
        }
    }
}

struct Object {
    sink: Sink,
    /// Whoever else is on the bus is not listened to.
    kwin: OwnedUniqueName,
    first: SyncSender<()>,
}

#[zbus::interface(name = "device_center.Front")]
impl Object {
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the interface macro hands the header over by value"
    )]
    fn in_front(&self, #[zbus(header)] header: zbus::message::Header<'_>, program: &str) {
        if header.sender() != Some(&*self.kwin) {
            return;
        }
        let _full = self.first.try_send(());
        self.sink.program(program);
    }
}

fn follow(sink: &Sink, stop: &Stop) -> zbus::Result<End> {
    let connection = Connection::open(Which::Session, Some(TIMEOUT))?;
    let owner = connection.call(DBUS, DBUS_PATH, (DBUS, "GetNameOwner"), &KWIN);
    let Ok(kwin) = owner.and_then(|o| o.body().deserialize()) else {
        return Ok(End::NotOffered);
    };
    let (first, started) = sync_channel(1);
    let object = Object {
        sink: sink.clone(),
        kwin,
        first,
    };
    connection.serve(OURS, object)?;
    let Some(us) = connection.unique_name() else {
        return Ok(End::Lost);
    };
    let Some(file) = std::env::var_os("XDG_RUNTIME_DIR")
        .and_then(|dir| File::write(Path::new(&dir), &SCRIPT.replace("%1", &us)))
    else {
        return Ok(End::Lost);
    };
    let loaded = Loaded::load(&connection, &file.0)?;
    let said = started.recv_timeout(TIMEOUT);
    // It has been read by then.
    drop(file);
    if said.is_err() {
        return Ok(End::Lost);
    }
    sink.state(FrontState::Watching);
    let end = until_it_ends(&connection, stop);
    drop(loaded);
    connection.close();
    Ok(end)
}

/// Waits for the end of the watch, or of the connection.
fn until_it_ends(connection: &Connection, stop: &Stop) -> End {
    let watched = connection.clone();
    let started = pipe_with(PipeFlags::CLOEXEC).map_err(std::io::Error::from);
    let ended = started.and_then(|(ended, tells)| {
        // It ends with the connection, which the caller closes.
        std::thread::Builder::new()
            .name("dc-front-bus".to_owned())
            .spawn(move || {
                watched.wait_for_end();
                drop(tells);
            })?;
        Ok(ended)
    });
    match ended.and_then(|ended| stop.wait(ended.as_fd())) {
        Ok(Woke::Stop) => End::Stopped,
        Ok(Woke::Ready) | Err(_) => End::Lost,
    }
}

/// The script's file, removed when this is dropped.
struct File(PathBuf);

impl File {
    fn write(dir: &Path, script: &str) -> Option<Self> {
        use std::os::unix::fs::OpenOptionsExt as _;
        let path = dir.join(format!("{NAME}-{}.js", std::process::id()));
        // One that a crash left, of a process that had this number.
        let _none = std::fs::remove_file(&path);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .ok()?;
        let this = Self(path);
        file.write_all(script.as_bytes()).ok()?;
        Some(this)
    }
}

impl Drop for File {
    fn drop(&mut self) {
        let _gone = std::fs::remove_file(&self.0);
    }
}

/// The script while `KWin` runs it.
struct Loaded(Proxy);

impl Loaded {
    fn load(connection: &Connection, file: &Path) -> zbus::Result<Self> {
        let scripting = Proxy::new(connection, KWIN, "/Scripting".to_owned(), SCRIPTING)?;
        let _was_there: bool = scripting.call("unloadScript", &(NAME,))?;
        let file = file.to_string_lossy();
        let _number: i32 = scripting.call("loadScript", &(file.as_ref(), NAME))?;
        let this = Self(scripting);
        this.0.call::<_, ()>("start", &())?;
        Ok(this)
    }
}

impl Drop for Loaded {
    fn drop(&mut self) {
        let gone: zbus::Result<bool> = self.0.call("unloadScript", &(NAME,));
        if gone.is_err() {
            tracing::debug!("KWin did not take the script away");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Rule A1: what is in front is not known any more, so the watch does not go on as if it were.
    #[test]
    fn when_the_bus_goes_away_the_watch_is_lost() {
        let (bus, other) = Connection::pair();
        let (read, write) = pipe_with(PipeFlags::CLOEXEC).unwrap();
        let (tx, ended) = sync_channel(1);
        let waits = std::thread::spawn(move || {
            tx.send(until_it_ends(&bus, &Stop::of(read))).unwrap();
        });
        other.close();
        let end = ended.recv_timeout(Duration::from_secs(10));
        drop(write);
        waits.join().unwrap();
        assert_eq!(end, Ok(End::Lost));
    }

    #[test]
    fn a_watch_that_is_over_is_not_a_lost_one() {
        let (bus, _other) = Connection::pair();
        let (read, write) = pipe_with(PipeFlags::CLOEXEC).unwrap();
        drop(write);
        assert_eq!(until_it_ends(&bus, &Stop::of(read)), End::Stopped);
    }

    #[test]
    fn the_script_calls_the_object_that_listens() {
        assert!(SCRIPT.contains(&format!("\"{OURS}\"")));
        assert!(SCRIPT.contains("\"InFront\""));
        assert_eq!(SCRIPT.matches("%1").count(), 1);
    }

    #[test]
    fn its_file_is_only_ours_to_read_and_is_removed() {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().unwrap();
        let file = File::write(dir.path(), "x").unwrap();
        let path = file.0.clone();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        drop(file);
        assert!(!path.exists());
    }
}
