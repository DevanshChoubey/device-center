//! Small text files of a person, on disk: read with a limit, written whole, and readable by this user only.

use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// How long to try again when the system refuses a file. While Windows replaces or deletes one, it refuses it to everybody else
/// for a moment. Other systems never do that, so a refusal there is the answer.
const REFUSED_WAIT: Duration = Duration::from_millis(if cfg!(windows) { 500 } else { 0 });
const REFUSED_LOOK: Duration = Duration::from_millis(5);
/// What Windows says of a file that another program has open and does not share.
const SHARING_VIOLATION: i32 = 32;

/// Does `what`, again for a moment as long as the system refuses the file ([`REFUSED_WAIT`]). It sleeps meanwhile, so never on
/// the UI thread: callers say [`crate::ui_guard::may_block`] first.
pub(crate) fn patiently<T>(what: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    patiently_for(REFUSED_WAIT, what)
}

fn patiently_for<T>(wait: Duration, mut what: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let began = Instant::now();
    loop {
        match what() {
            Err(e) if is_refused(&e) && began.elapsed() < wait => std::thread::sleep(REFUSED_LOOK),
            done => return done,
        }
    }
}

fn is_refused(error: &io::Error) -> bool {
    error.kind() == ErrorKind::PermissionDenied || error.raw_os_error() == Some(SHARING_VIOLATION)
}

/// Reads `path`, but never more than one byte over `limit`, so that a larger file can be told. `None` for what is no regular
/// file: opening a pipe would wait.
pub(crate) fn read(path: &Path, limit: usize) -> io::Result<Option<Vec<u8>>> {
    if !patiently(|| fs::metadata(path))?.is_file() {
        return Ok(None);
    }
    let limit = u64::try_from(limit).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    patiently(|| File::open(path))?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)?;
    Ok(Some(bytes))
}

/// Puts `text` in the place of the file `name` in `dir`: whole to a new file, then over the old one, so a crash leaves one of
/// the two.
pub(crate) fn replace(dir: &Path, name: &str, text: &str) -> io::Result<()> {
    put_in_place(dir, name, text, true)
}

/// The same without waiting for the disk: after a power cut the file can be gone or empty.
pub(crate) fn replace_unsynced(dir: &Path, name: &str, text: &str) -> io::Result<()> {
    put_in_place(dir, name, text, false)
}

fn put_in_place(dir: &Path, name: &str, text: &str, sync: bool) -> io::Result<()> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    fs::create_dir_all(dir)?;
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = dir.join(format!("{name}.{}.{number}.tmp", std::process::id()));
    let written = write(&temp, text, true, sync)
        .and_then(|()| patiently(|| fs::rename(&temp, dir.join(name))));
    written.inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}

/// Writes a new file, never over one that is there ([`ErrorKind::AlreadyExists`]).
pub(crate) fn write_new(path: &Path, text: &str) -> io::Result<()> {
    write(path, text, false, true)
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

fn write(path: &Path, text: &str, over: bool, sync: bool) -> io::Result<()> {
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
    if sync {
        file.sync_all()?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicBool;

    use super::*;

    #[test]
    fn a_refused_file_is_tried_again_but_not_for_ever() {
        let refused = || io::Error::from(ErrorKind::PermissionDenied);
        let long = Duration::from_secs(60);
        let mut left = [Err(refused()), Err(io::Error::from_raw_os_error(32)), Ok(7)].into_iter();
        assert_eq!(patiently_for(long, || left.next().unwrap()).unwrap(), 7);
        // Anything else is an answer.
        let mut asked = 0;
        let missing = patiently_for(long, || {
            asked += 1;
            Err::<(), _>(io::Error::from(ErrorKind::NotFound))
        });
        assert_eq!(
            (missing.unwrap_err().kind(), asked),
            (ErrorKind::NotFound, 1)
        );
        let end = patiently_for(Duration::from_millis(20), || Err::<(), _>(refused()));
        assert_eq!(end.unwrap_err().kind(), ErrorKind::PermissionDenied);
        let mut asked = 0;
        let _ = patiently_for(Duration::ZERO, || {
            asked += 1;
            Err::<(), _>(refused())
        });
        assert_eq!(asked, 1);
    }

    /// On Windows, a file that is replaced is refused to whoever reads it at that moment, and one that is read cannot be replaced.
    #[test]
    fn reading_and_replacing_at_once_never_fails() {
        let dir = tempfile::tempdir().unwrap();
        replace(dir.path(), "a.json", "0").unwrap();
        let over = AtomicBool::new(false);
        std::thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    while !over.load(Ordering::Relaxed) {
                        let read =
                            read(&dir.path().join("a.json"), 10).map(|bytes| bytes.is_some());
                        assert!(matches!(read, Ok(true)), "{read:?}");
                    }
                });
            }
            let written: Vec<_> = (0..60)
                .map(|n| replace(dir.path(), "a.json", &n.to_string()))
                .collect();
            over.store(true, Ordering::Relaxed);
            assert!(written.iter().all(Result::is_ok), "{written:?}");
        });
        let last = read(&dir.path().join("a.json"), 10).unwrap();
        assert_eq!(last.as_deref(), Some(b"59".as_slice()));
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 1);
    }

    /// Another program has the file for itself for a moment.
    #[cfg(windows)]
    #[test]
    fn a_file_held_by_another_program_is_waited_for() {
        use std::os::windows::fs::OpenOptionsExt as _;

        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.json");
        replace(dir.path(), "a.json", "old").unwrap();
        for reads in [true, false] {
            let held = OpenOptions::new()
                .read(true)
                .share_mode(0)
                .open(&path)
                .unwrap();
            assert!(File::open(&path).is_err());
            std::thread::scope(|scope| {
                scope.spawn(move || {
                    std::thread::sleep(Duration::from_millis(50));
                    drop(held);
                });
                if reads {
                    assert_eq!(read(&path, 10).unwrap().as_deref(), Some(b"old".as_slice()));
                } else {
                    replace(dir.path(), "a.json", "new").unwrap();
                }
            });
        }
        assert_eq!(fs::read_to_string(&path).unwrap(), "new");
    }
}
