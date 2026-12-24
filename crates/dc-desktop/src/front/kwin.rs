//! The program in front of Plasma on Wayland: `KWin` offers it to its own scripts only, so it is given one of a few
//! lines, which calls an object of ours on the session bus. `KWin` forgets it when the watch ends, or when it ends.
//!
//! derived-doc: `workspace.windowActivated` and `activeWindow` (Plasma 6), `clientActivated` and `activeClient`
//! (Plasma 5), `resourceClass` and `callDBus`: <https://develop.kde.org/docs/plasma/kwin/api/>, read 2026-12-24.
//! `loadScript`, `unloadScript` and `start` of `org.kde.kwin.Scripting`: `KWin`'s own D-Bus introspection. Tried on
//! `kwin_wayland --virtual` (`docs/research/program-in-front.md`).

use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::Duration;

use zbus::blocking::{Connection, Proxy, connection, fdo::DBusProxy};
use zbus::names::{BusName, OwnedUniqueName};

use super::linux::{End, Stop};
use super::{FrontState, Sink};

const KWIN: &str = "org.kde.KWin";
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
            let refused = if let zbus::Error::MethodError(name, ..) = &error {
                Some(name.as_str())
            } else {
                None
            };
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
    let connection = connection::Builder::session()?
        .method_timeout(TIMEOUT)
        .build()?;
    let owner = DBusProxy::new(&connection)?.get_name_owner(BusName::try_from(KWIN)?);
    let Ok(kwin) = owner else {
        return Ok(End::NotOffered);
    };
    let (first, started) = sync_channel(1);
    let object = Object {
        sink: sink.clone(),
        kwin,
        first,
    };
    connection.object_server().at(OURS, object)?;
    let Some(us) = connection.unique_name().map(ToString::to_string) else {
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
    stop.wait_for_end();
    drop(loaded);
    Ok(End::Stopped)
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
struct Loaded<'a>(Proxy<'a>);

impl Loaded<'_> {
    fn load(connection: &Connection, file: &Path) -> zbus::Result<Self> {
        let scripting = Proxy::new(connection, KWIN, "/Scripting", SCRIPTING)?;
        let _was_there: bool = scripting.call("unloadScript", &(NAME,))?;
        let file = file.to_string_lossy();
        let _number: i32 = scripting.call("loadScript", &(file.as_ref(), NAME))?;
        let this = Self(scripting);
        this.0.call::<_, _, ()>("start", &())?;
        Ok(this)
    }
}

impl Drop for Loaded<'_> {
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
