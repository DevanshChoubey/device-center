//! The programs run to install an update or open a page: always an argument list, never a shell.

use std::ffi::OsStr;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

/// How a program ended and what it printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Output {
    /// Its exit code; `None` when a signal ended it.
    pub code: Option<i32>,
    /// What it wrote to standard output.
    pub stdout: String,
}

/// Runs programs; the tests give a fake that runs nothing.
pub trait Launcher: Send {
    /// Runs `program` and waits for it.
    ///
    /// # Errors
    /// When it cannot be started.
    fn output(&self, program: &str, args: &[&OsStr]) -> io::Result<Output>;

    /// Starts `program` and does not wait for it.
    ///
    /// # Errors
    /// When it cannot be started.
    fn start(&self, program: &Path, args: &[&OsStr]) -> io::Result<()>;
}

/// The system's own programs.
#[derive(Debug, Clone, Copy, Default)]
pub struct Programs;

impl Launcher for Programs {
    fn output(&self, program: &str, args: &[&OsStr]) -> io::Result<Output> {
        let out = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()?;
        Ok(Output {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
        })
    }

    fn start(&self, program: &Path, args: &[&OsStr]) -> io::Result<()> {
        let mut child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        // Collects the child when it ends, so none is left behind.
        std::thread::Builder::new()
            .name("dc-update-child".to_owned())
            .spawn(move || drop(child.wait()))?;
        Ok(())
    }
}
