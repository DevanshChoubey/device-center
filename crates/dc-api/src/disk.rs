//! Small text files of a person, on disk: read with a limit, written whole, and readable by this user only.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};

/// Reads `path`, but never more than one byte over `limit`, so that a larger file can be told. `None` for what is no regular
/// file: opening a pipe would wait.
pub(crate) fn read(path: &Path, limit: usize) -> io::Result<Option<Vec<u8>>> {
    if !fs::metadata(path)?.is_file() {
        return Ok(None);
    }
    let limit = u64::try_from(limit).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    File::open(path)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// Puts `text` in the place of the file `name` in `dir`: whole to a new file, then over the old one, so a crash leaves one of
/// the two.
pub(crate) fn replace(dir: &Path, name: &str, text: &str) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    fs::create_dir_all(dir)?;
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!("{name}.{}.{number}.tmp", std::process::id()));
    let written = write(&temp, text, true).and_then(|()| fs::rename(&temp, dir.join(name)));
    written.inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}

/// Writes a new file, never over one that is there ([`ErrorKind::AlreadyExists`]).
pub(crate) fn write_new(path: &Path, text: &str) -> io::Result<()> {
    write(path, text, false)
}

/// Writes a new file into `folder`, under a name with the day in it, and never over another one. Its name.
pub(crate) fn write_with_day(
    folder: &Path,
    start: &str,
    day: &str,
    text: &str,
) -> io::Result<String> {
    for number in 1..100_u32 {
        let name = if number == 1 {
            format!("{start}-{day}.json")
        } else {
            format!("{start}-{day}-{number}.json")
        };
        match write_new(&folder.join(&name), text) {
            Ok(()) => return Ok(name),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(ErrorKind::AlreadyExists.into())
}

fn write(path: &Path, text: &str, over: bool) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.write(true);
    if over {
        options.create(true).truncate(true);
    } else {
        options.create_new(true);
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    let mut file = options.open(path)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()
}
