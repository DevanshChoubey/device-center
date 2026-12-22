//! The Linux [`Host`]: `pw-dump` and `pw-cli`, and a `pipewire -c` process of our own. Its
//! configuration and the record of it live in `$XDG_RUNTIME_DIR/device-center`, which the system
//! empties at logout; nothing of the user's sound configuration is read or written.

use std::fs;
use std::io::Write as _;
use std::os::unix::fs::{DirBuilderExt as _, OpenOptionsExt as _};
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use super::config::address_text;
use super::engine::{Host, Record};
use super::profile::{Parsed, parse};
use crate::DesktopError;
use crate::mic::parse_address;
use crate::mic::wireplumber::{TIMEOUT, run};

const CONFIG: &str = "soundfix.conf";
const STATE: &str = "soundfix.state";

/// The filter process of this user's `PipeWire`.
#[derive(Debug)]
pub struct PipeWireHost {
    dir: PathBuf,
    program: String,
    child: Option<Child>,
}

/// The state file: two comment lines and the profile's text.
fn state_text(pid: u32, record: &Record) -> String {
    format!(
        "# {pid} {}\n# {}\n{}",
        address_text(record.address),
        record.name,
        record.applied.text()
    )
}

fn read_state(text: &str) -> Option<(u32, Record)> {
    let mut lines = text.lines();
    let (pid, address) = lines.next()?.strip_prefix("# ")?.split_once(' ')?;
    let name = lines.next()?.strip_prefix("# ")?.to_owned();
    let Ok(Parsed::Parametric(applied)) = parse(text.as_bytes()) else {
        return None;
    };
    let record = Record {
        name,
        address: parse_address(address)?,
        applied,
    };
    Some((pid.parse().ok()?, record))
}

impl PipeWireHost {
    /// A host that keeps its two files in `dir` and runs `program` as the filter process.
    #[must_use]
    pub fn new(dir: PathBuf, program: String) -> Self {
        Self {
            dir,
            program,
            child: None,
        }
    }

    /// The user's session, or `None` without `XDG_RUNTIME_DIR`.
    #[must_use]
    pub fn from_env() -> Option<Self> {
        let runtime = PathBuf::from(std::env::var_os("XDG_RUNTIME_DIR")?);
        runtime
            .is_absolute()
            .then(|| Self::new(runtime.join("device-center"), "pipewire".to_owned()))
    }

    fn state(&self) -> Option<(u32, Record)> {
        read_state(&fs::read_to_string(self.dir.join(STATE)).ok()?)
    }

    /// Whether `pid` is a process we started: one of its arguments is our configuration file.
    /// A process number can be reused, so nothing else is ever signalled.
    fn ours(&self, pid: u32) -> bool {
        let config = self.dir.join(CONFIG);
        let config = config.as_os_str().as_encoded_bytes();
        fs::read(format!("/proc/{pid}/cmdline"))
            .is_ok_and(|line| line.split(|b| *b == 0).any(|arg| arg == config))
    }

    fn write(&self, name: &str, text: &str) -> Result<(), DesktopError> {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&self.dir)?;
        fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(self.dir.join(name))?
            .write_all(text.as_bytes())?;
        Ok(())
    }
}

impl Host for PipeWireHost {
    fn dump(&mut self) -> Result<String, DesktopError> {
        run("pw-dump", &[], TIMEOUT)
    }

    fn start(&mut self, config: &str, record: &Record) -> Result<(), DesktopError> {
        self.write(CONFIG, config)?;
        let child = Command::new(&self.program)
            .arg("-c")
            .arg(self.dir.join(CONFIG))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // Its own group: Ctrl-C in the terminal that turned it on does not end it.
            .process_group(0)
            .spawn()?;
        let pid = child.id();
        self.child = Some(child);
        if let Err(e) = self.write(STATE, &state_text(pid, record)) {
            if let Some(mut child) = self.child.take() {
                let _ignored = child.kill();
                let _ignored = child.wait();
            }
            return Err(e);
        }
        Ok(())
    }

    fn record(&mut self) -> Option<Record> {
        self.state().map(|(_, record)| record)
    }

    fn alive(&mut self) -> bool {
        if let Some(child) = &mut self.child {
            return matches!(child.try_wait(), Ok(None));
        }
        self.state().is_some_and(|(pid, _)| self.ours(pid))
    }

    fn set_controls(&mut self, node: u64, value: &str) -> Result<(), DesktopError> {
        run(
            "pw-cli",
            &["set-param", &node.to_string(), "Props", value],
            TIMEOUT,
        )
        .map(drop)
    }

    fn stop(&mut self) -> Result<(), DesktopError> {
        if let Some(mut child) = self.child.take() {
            let _ignored = child.kill();
            child.wait()?;
        } else if let Some((pid, _)) = self.state()
            && self.ours(pid)
        {
            run("kill", &[&pid.to_string()], TIMEOUT)?;
            let mut tries = 0u32;
            while self.ours(pid) {
                tries = tries.saturating_add(1);
                if tries > 100 {
                    return Err(DesktopError::Refused(
                        "the filter process did not stop".to_owned(),
                    ));
                }
                self.wait(Duration::from_millis(20));
            }
        }
        for name in [STATE, CONFIG] {
            match fs::remove_file(self.dir.join(name)) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
                _ => {}
            }
        }
        Ok(())
    }

    fn wait(&mut self, time: Duration) {
        std::thread::sleep(time);
    }
}

#[cfg(test)]
mod tests {
    use super::super::profile::{Filter, FilterKind, Profile};
    use super::*;

    fn record() -> Record {
        Record {
            name: "Made Up 1".to_owned(),
            address: [2, 0, 0, 0, 0, 1],
            applied: Profile {
                preamp: -6100,
                filters: vec![Filter {
                    kind: FilterKind::Peaking,
                    freq: 1_000_000,
                    gain: 6000,
                    q: 1000,
                }],
            },
        }
    }

    #[test]
    fn a_process_is_remembered_found_again_and_stopped() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path().join("run");
        // Stands in for pipewire: stays alive with the config path among its arguments.
        let fake = tmp.path().join("fake-pipewire");
        fs::write(&fake, "#!/bin/sh\nwhile :; do sleep 0.1; done\n").unwrap();
        fs::set_permissions(&fake, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
        let program = fake.to_string_lossy().into_owned();
        let mut first = PipeWireHost::new(dir.clone(), program.clone());
        first.start("config", &record()).unwrap();
        // A second `dcx` run: only the files.
        let mut second = PipeWireHost::new(dir.clone(), program);
        assert_eq!(second.record(), Some(record()));
        std::thread::sleep(Duration::from_millis(200));
        assert!(second.alive());
        let reaper = std::thread::spawn(move || {
            // The first one is still the parent here; reap so the process leaves /proc.
            first.child.take().unwrap().wait().unwrap();
        });
        second.stop().unwrap();
        reaper.join().unwrap();
        assert_eq!(second.record(), None);
        assert!(!dir.join(CONFIG).exists());
    }

    #[test]
    fn a_reused_process_number_is_never_signalled() {
        let tmp = tempfile::tempdir().unwrap();
        let mut host = PipeWireHost::new(tmp.path().to_path_buf(), "unused".to_owned());
        // This test process: alive, but not started with our file.
        host.write(STATE, &state_text(std::process::id(), &record()))
            .unwrap();
        assert!(!host.alive());
        host.stop().unwrap();
        assert_eq!(host.record(), None);
    }
}
