//! Linux: mice whose settings come with their keys, through the helper program of `dc-mouse-helper`. This program never
//! has such an interface open; what the helper gives it are answers to its questions and nothing else.

use std::fs::File;
use std::io::{Read as _, Write as _};
use std::os::fd::OwnedFd;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use dc_mouse_helper::PROGRAM;
use dc_mouse_helper::wire::{ANSWER, Hello, Question, Refusal, read_answer};
use dc_protocol::input::Frame;
use rustix::event::{PollFd, PollFlags, Timespec, poll};

use super::{HidError, InputLink};

/// Starts it with the rights its policy file gives (`packaging/linux`), and never asks for a password.
const PKEXEC: &str = "/usr/bin/pkexec";
/// How long the first answer may take: the service that knows the policy may have to start.
const START: Duration = Duration::from_secs(10);
/// How long any other may take. The helper itself waits for the mouse up to [`dc_mouse_helper::LONGEST`].
const LIMIT: Duration = Duration::from_secs(3);
/// What is said of a helper that was not installed with this program.
const OTHER: &str = "the helper program is of another version";
/// How long it is left alone after it was not allowed to start: each try is a line in the log of the system.
const REFUSED: Duration = Duration::from_mins(10);
/// After how long, and after how long without a question, another one is started for the next question. It ends by itself a
/// little later (`dc_mouse_helper::Limits`: 60 and 10 seconds).
const OLD: Duration = Duration::from_secs(45);
const IDLE: Duration = Duration::from_secs(6);
/// How long its end is waited for. It ends as soon as nobody asks.
const END: Duration = Duration::from_millis(500);

/// A helper that runs, and the pipes to it.
pub(super) struct Running {
    /// Closed first of all, which is its end.
    pub(super) to: Option<File>,
    pub(super) from: File,
    pub(super) child: Option<Child>,
}

/// How a helper is started.
pub(super) type Start = Arc<dyn Fn() -> Result<Running, HidError> + Send + Sync>;

/// The helper program of this computer.
pub(super) struct Helper {
    start: Start,
    /// When it was not allowed to start.
    refused: Mutex<Option<Instant>>,
}

impl std::fmt::Debug for Helper {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Helper")
    }
}

impl Helper {
    /// The installed one.
    pub(super) fn installed() -> Self {
        Self::started_by(Arc::new(|| run(Path::new(PKEXEC), Path::new(PROGRAM))))
    }

    /// One that `start` starts, for tests.
    pub(super) fn started_by(start: Start) -> Self {
        Self {
            start,
            refused: Mutex::new(None),
        }
    }

    /// Starts a conversation with the mouse with these ids at the USB port `port`.
    pub(super) fn open(&self, ids: (u16, u16), port: &str) -> Result<Box<dyn InputLink>, HidError> {
        let hello = Hello::new(ids, port).map_err(|_| HidError::NotTheListedInterface)?;
        let mut refused = self.refused.lock().unwrap_or_else(PoisonError::into_inner);
        if refused.is_some_and(|at| at.elapsed() < REFUSED) {
            return Err(HidError::PermissionDenied);
        }
        let heard = Link::start(Arc::clone(&self.start), &hello);
        // It said nothing at all: it did not run.
        *refused = matches!(heard, Err(HidError::PermissionDenied)).then(Instant::now);
        Ok(Box::new(heard?))
    }
}

/// Runs the helper `program`. Its arguments are none: `pkexec` writes them into the log of the system.
fn run(pkexec: &Path, program: &Path) -> Result<Running, HidError> {
    if !program.is_file() || !pkexec.is_file() {
        return Err(HidError::PermissionDenied);
    }
    let mut child = Command::new(pkexec)
        .arg("--disable-internal-agent")
        .arg(program)
        .env_clear()
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| HidError::PermissionDenied)?;
    let pipes = child.stdin.take().zip(child.stdout.take());
    let (to, from) = pipes.ok_or(HidError::PermissionDenied)?;
    Ok(Running {
        to: Some(File::from(OwnedFd::from(to))),
        from: File::from(OwnedFd::from(from)),
        child: Some(child),
    })
}

struct Link {
    start: Start,
    hello: Hello,
    running: Running,
    /// When it was started, and when it last answered.
    since: Instant,
    heard: Instant,
    /// What answered the last report, until it is read.
    answer: Vec<u8>,
}

/// Our word for what the helper says.
fn error(why: Refusal) -> HidError {
    match why {
        Refusal::Unplugged => HidError::Unplugged,
        Refusal::NotListed | Refusal::NotAllowed => HidError::NotTheListedInterface,
        Refusal::Failed => HidError::Os(why.to_string()),
        // It did not know the first byte of what it was told, or not the lengths.
        Refusal::Unknown => HidError::Os(OTHER.to_owned()),
    }
}

impl Link {
    /// Starts a helper and says which mouse is meant.
    fn start(start: Start, hello: &Hello) -> Result<Self, HidError> {
        let running = start()?;
        let mut link = Self {
            start,
            hello: hello.clone(),
            running,
            since: Instant::now(),
            heard: Instant::now(),
            answer: Vec::new(),
        };
        link.ask(&hello.bytes(), START)?;
        Ok(link)
    }

    /// Sends a block and waits for its answer.
    fn ask(&mut self, block: &[u8], limit: Duration) -> Result<Vec<u8>, HidError> {
        let gone = |_| HidError::PermissionDenied;
        let to = self.running.to.as_mut().ok_or(HidError::PermissionDenied)?;
        to.write_all(block).map_err(gone)?;
        let end = Instant::now().checked_add(limit);
        let mut bytes = [0; ANSWER];
        let mut read = 0;
        while let Some(rest) = bytes.get_mut(read..).filter(|r| !r.is_empty()) {
            let left = end.map(|e| e.saturating_duration_since(Instant::now()));
            let left = Timespec::try_from(left.unwrap_or_default()).unwrap_or_default();
            let mut all = [PollFd::new(&self.running.from, PollFlags::IN)];
            match poll(&mut all, Some(&left)) {
                Ok(0) => {
                    return Err(HidError::Os(
                        "the helper program does not answer".to_owned(),
                    ));
                }
                Ok(_) => {}
                Err(rustix::io::Errno::INTR) => continue,
                Err(e) => return Err(HidError::Os(e.to_string())),
            }
            match self.running.from.read(rest) {
                // It said something, and less than an answer has here.
                Ok(0) if read > 0 => return Err(HidError::Os(OTHER.to_owned())),
                Ok(0) => return Err(HidError::PermissionDenied),
                Ok(n) => read = read.saturating_add(n),
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                Err(e) => return Err(HidError::Os(e.to_string())),
            }
        }
        let unknown = |_| HidError::Os(OTHER.to_owned());
        self.heard = Instant::now();
        read_answer(&bytes).map_err(unknown)?.map_err(error)
    }
}

/// In a conversation it ran before: that it does not now says nothing about the right to run it.
fn ended(error: HidError) -> HidError {
    match error {
        HidError::PermissionDenied => HidError::Os("the helper program ended".to_owned()),
        other @ (HidError::Unplugged
        | HidError::NotTheListedInterface
        | HidError::NotOnThisPlatform
        | HidError::Os(_)) => other,
    }
}

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        // Whatever comes of this one, the answer of the question before is not its answer.
        self.answer.clear();
        let question = Question::new(frame.bytes()).map_err(|_| HidError::NotTheListedInterface)?;
        // Only between two questions. One that was sent is never sent again: nobody knows how far it came.
        if self.since.elapsed() > OLD || self.heard.elapsed() > IDLE {
            *self = Self::start(Arc::clone(&self.start), &self.hello).map_err(ended)?;
        }
        self.answer = self.ask(&question.bytes(), LIMIT).map_err(ended)?;
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        // One report answers one question; there is no other to wait for.
        Ok(std::mem::take(&mut self.answer))
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        // It has other rights than this program, which cannot stop it: without its pipe it stops by itself.
        self.running.to = None;
        let Some(child) = &mut self.running.child else {
            return;
        };
        let start = Instant::now();
        while matches!(child.try_wait(), Ok(None)) && start.elapsed() < END {
            std::thread::sleep(Duration::from_millis(2));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt as _;

    use super::*;

    /// A program in place of `pkexec`: what it does is in `script`, and the first argument it gets is ours.
    fn pretend(script: &str) -> (tempfile::TempDir, Result<Running, HidError>) {
        // One at a time: a program that is started while the script is written would have it open, and Linux runs no file that is
        // open for writing.
        static ONE: Mutex<()> = Mutex::new(());
        let _one = ONE.lock().unwrap_or_else(PoisonError::into_inner);
        let dir = tempfile::tempdir().unwrap();
        let (pkexec, program) = (dir.path().join("pkexec"), dir.path().join("helper"));
        std::fs::write(&pkexec, format!("#!/bin/sh\n{script}\n")).unwrap();
        std::fs::set_permissions(&pkexec, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(&program, "").unwrap();
        let running = run(&pkexec, &program);
        (dir, running)
    }

    #[test]
    fn it_is_started_without_a_question_an_argument_or_our_environment() {
        let (dir, running) = pretend("echo \"$# $1 $2\"; env | grep -c -v -E '^(PWD|SHLVL|_)='");
        let mut said = String::new();
        running.unwrap().from.read_to_string(&mut said).unwrap();
        let program = dir.path().join("helper");
        let expected = format!("2 --disable-internal-agent {}\n0\n", program.display());
        assert_eq!(said, expected);
    }

    #[test]
    fn without_the_program_or_the_right_nothing_is_pretended() {
        let missing = Path::new("/nowhere/helper");
        let started = run(Path::new("/bin/sh"), missing);
        assert_eq!(started.err(), Some(HidError::PermissionDenied));
        // `pkexec` ends with 127 and says nothing in the pipe. It is not tried again for a while.
        let (start, tries) = counted("exit 127".to_owned());
        let helper = Helper::started_by(start);
        for _ in 0..3 {
            let opened = helper.open((0x373B, 0x101B), "1-4");
            assert_eq!(opened.err(), Some(HidError::PermissionDenied));
        }
        assert_eq!(tries.lock().unwrap().len(), 1);
    }

    /// An answer: nothing, and as many zeros as belong to it.
    const NOTHING: &str = "head -c 67 /dev/zero";

    /// Starts `script` each time, and counts that.
    fn counted(script: String) -> (Start, Arc<Mutex<Vec<tempfile::TempDir>>>) {
        let starts = Arc::new(Mutex::new(Vec::new()));
        let all = Arc::clone(&starts);
        let start = Arc::new(move || {
            let (dir, running) = pretend(&script);
            all.lock().unwrap().push(dir);
            running
        });
        (start, starts)
    }

    #[test]
    fn one_that_ends_in_the_middle_was_not_reached_and_nothing_is_sent_again() {
        // It greets, takes one question and ends without a word.
        let (start, starts) = counted(format!("head -c 37 >&2; {NOTHING}; head -c 66 >&2"));
        let helper = Helper::started_by(start);
        let mut link = helper.open((0x373B, 0x101B), "1-4").unwrap();
        let mut change = vec![8, 7, 0, 0, 0, 2, 2, 0x53];
        change.resize(16, 0);
        change.push(0xEF);
        let change = Frame::new(dc_protocol::input::Family::Atk, change).unwrap();
        let said = Err(HidError::Os("the helper program ended".to_owned()));
        assert_eq!(link.send(&change), said);
        assert_eq!(link.fetch(), Ok(Vec::new()));
        assert_eq!(starts.lock().unwrap().len(), 1);
        // The next conversation starts a new one.
        assert!(helper.open((0x373B, 0x101B), "1-4").is_ok());
        assert_eq!(starts.lock().unwrap().len(), 2);
    }

    // The first version read the same greeting, said 66 bytes, "asked in a way it does not know", and ended.
    #[test]
    fn a_helper_of_another_version_is_said_in_so_many_words() {
        let said = Some(HidError::Os(
            "the helper program is of another version".to_owned(),
        ));
        for (state, rest) in [("005", 65), ("005", 66), ("000", 65), ("011", 66)] {
            let script = format!("head -c 37 >&2; printf '\\{state}'; head -c {rest} /dev/zero");
            let (start, _starts) = counted(script);
            let opened = Helper::started_by(start).open((0x373B, 0x101B), "1-4");
            assert_eq!(opened.err(), said, "{state} {rest}");
        }
    }

    #[test]
    fn an_answer_of_before_is_never_that_of_a_question_that_failed() {
        // It answers the first question with one byte, and ends at the second.
        let one = "printf '\\000\\001\\010'; head -c 64 /dev/zero";
        let script = format!("head -c 37 >&2; {NOTHING}; head -c 66 >&2; {one}; head -c 66 >&2");
        let (start, _starts) = counted(script);
        let mut link = Helper::started_by(start)
            .open((0x373B, 0x101B), "1-4")
            .unwrap();
        let mut asked = vec![8, 4];
        asked.resize(16, 0);
        asked.push(0x49);
        let asked = Frame::new(dc_protocol::input::Family::Atk, asked).unwrap();
        // Nobody fetches the first answer.
        assert_eq!(link.send(&asked), Ok(()));
        assert!(link.send(&asked).is_err());
        assert_eq!(link.fetch(), Ok(Vec::new()));
    }

    #[test]
    fn a_long_conversation_goes_on_with_a_new_helper() {
        let take = "head -c 66 >&2";
        let (start, starts) = counted(format!(
            "head -c 37 >&2; {NOTHING}; {take}; {NOTHING}; {take}; {NOTHING}; cat >&2"
        ));
        let hello = Hello::new((0x373B, 0x101B), "1-4").unwrap();
        let mut link = Link::start(start, &hello).unwrap();
        let mut asked = vec![8, 4];
        asked.resize(16, 0);
        asked.push(0x49);
        let asked = Frame::new(dc_protocol::input::Family::Atk, asked).unwrap();
        assert_eq!(link.send(&asked), Ok(()));
        assert_eq!(starts.lock().unwrap().len(), 1);
        link.since = Instant::now().checked_sub(OLD * 2).unwrap();
        assert_eq!(link.send(&asked), Ok(()));
        assert_eq!(starts.lock().unwrap().len(), 2);
        link.heard = Instant::now().checked_sub(IDLE * 2).unwrap();
        assert_eq!(link.send(&asked), Ok(()));
        assert_eq!(starts.lock().unwrap().len(), 3);
        let limits = dc_mouse_helper::Limits::default();
        assert!(OLD + LIMIT < limits.whole && IDLE < limits.idle);
        // Twice as long as the helper waits for the slowest mouse: what it says always comes in time.
        assert!(dc_mouse_helper::LONGEST * 2 < LIMIT);
    }
}
