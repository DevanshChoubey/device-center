//! What "Install and restart" does, per system. Only ever called for the user's click, and only
//! with a file that was just verified again.

use std::ffi::OsStr;
use std::io;

use crate::engine::Engine;
use crate::{Channel, Launcher, Phase, Problem};

impl Engine {
    /// Installs the verified download.
    pub fn install(&mut self) {
        let Phase::Ready(version) = self.status().phase else {
            return;
        };
        if version <= self.config.current {
            return;
        }
        let Ok((file, bytes, path)) = self.verified(version) else {
            self.forget_downloads();
            self.set(Phase::Available(version), Some(Problem::Verify));
            return;
        };
        match self.config.channel {
            Channel::Deb => self.deb(version, &bytes, &path),
            Channel::WindowsSetup => self.setup(version, file, &path),
            Channel::MacApp => self.mac_app(version, &path),
            Channel::MacDrag => self.disk_image(version, &path),
            Channel::Manual | Channel::Managed => {}
        }
    }

    /// The package manager installs from a sealed copy in memory, so what root reads is what was
    /// verified, whatever happens to the file meanwhile. The system asks for the password.
    #[cfg(target_os = "linux")]
    fn deb(&mut self, version: crate::Version, bytes: &[u8], path: &std::path::Path) {
        if !self.only_replaces_itself(path) {
            self.set(Phase::Ready(version), Some(Problem::Install));
            return;
        }
        self.set(Phase::Installing(version), None);
        let installed = sealed(bytes).and_then(|copy| {
            use std::os::fd::AsRawFd as _;
            let path = format!("/proc/{}/fd/{}", std::process::id(), copy.as_raw_fd());
            let args = ["/usr/bin/dpkg", "--install", &path].map(OsStr::new);
            self.launcher.output("/usr/bin/pkexec", &args)
        });
        match installed.map(|out| out.code) {
            Ok(Some(0)) => {
                self.forget_downloads();
                self.set(Phase::Installed(version), None);
                let exe = self.config.exe.clone();
                self.set_restart(crate::Restart::Relaunch(exe));
            }
            // pkexec(1): 126 when the user closed the password prompt.
            Ok(Some(126)) => self.set(Phase::Ready(version), None),
            other => {
                tracing::warn!(?other, "the package was not installed");
                self.set(Phase::Ready(version), Some(Problem::Install));
            }
        }
    }

    /// `dpkg` installs no dependencies, so it is only used when the package manager says this
    /// package is all that changes. Asked without rights (`--simulate`).
    #[cfg(target_os = "linux")]
    fn only_replaces_itself(&self, path: &std::path::Path) -> bool {
        let args = [
            OsStr::new("--simulate"),
            OsStr::new("install"),
            path.as_os_str(),
        ];
        self.launcher
            .output("/usr/bin/apt-get", &args)
            .is_ok_and(|out| {
                out.code == Some(0)
                    && out
                        .stdout
                        .lines()
                        .filter(|l| l.starts_with("Inst ") || l.starts_with("Remv "))
                        .all(|l| l.starts_with("Inst device-center "))
            })
    }

    #[cfg(not(target_os = "linux"))]
    fn deb(&mut self, version: crate::Version, _bytes: &[u8], _path: &std::path::Path) {
        self.set(Phase::Ready(version), Some(Problem::Install));
    }

    /// The setup program. `file` stays open, which on Windows keeps the checked file from being
    /// changed or replaced.
    fn setup(&mut self, version: crate::Version, file: std::fs::File, path: &std::path::Path) {
        // Inno Setup: a progress window only, close the app, start it again after
        // (packaging/windows/device-center.iss).
        let args = [
            "/SILENT",
            "/SP-",
            "/NORESTART",
            "/CLOSEAPPLICATIONS",
            "/RESTARTAPP=1",
        ]
        .map(OsStr::new);
        self.held.push(file);
        if let Err(error) = self.launcher.start(path, &args) {
            tracing::warn!(%error, "the setup program did not start");
            self.set(Phase::Ready(version), Some(Problem::Install));
            return;
        }
        self.set(Phase::Installing(version), None);
        self.set_restart(crate::Restart::Quit);
    }

    /// Swaps the app bundle for the one in the disk image. When that does not work, for example
    /// because macOS lets no app change another, the installed app is untouched and the user
    /// drags the new one. No quarantine mark here: our own signature was checked.
    #[cfg(unix)]
    fn mac_app(&mut self, version: crate::Version, path: &std::path::Path) {
        self.set(Phase::Installing(version), None);
        let (exe, current) = (&self.config.exe, self.config.current);
        match crate::bundle::replace(self.launcher.as_ref(), exe, current, version, path) {
            Ok(exe) => {
                self.forget_downloads();
                self.set(Phase::Installed(version), None);
                self.set_restart(crate::Restart::Relaunch(exe));
            }
            Err(error) => {
                tracing::warn!(%error, "the app was not replaced: opening the disk image");
                self.disk_image(version, path);
            }
        }
    }

    #[cfg(not(unix))]
    fn mac_app(&mut self, version: crate::Version, path: &std::path::Path) {
        self.disk_image(version, path);
    }

    /// The disk image, marked as downloaded from the internet first: the app is not notarized,
    /// and Gatekeeper must ask about it as it does for a browser's download.
    fn disk_image(&mut self, version: crate::Version, path: &std::path::Path) {
        let now = self.clock.now().as_millis() / 1000;
        let mark = format!("0081;{now:x};device-center;");
        let args = [
            OsStr::new("-w"),
            OsStr::new("com.apple.quarantine"),
            OsStr::new(&mark),
            path.as_os_str(),
        ];
        let marked = self.launcher.output("/usr/bin/xattr", &args);
        let opened = marked.and_then(|out| {
            if out.code != Some(0) {
                return Err(io::Error::other("the download could not be marked"));
            }
            self.launcher
                .start(std::path::Path::new("/usr/bin/open"), &[path.as_os_str()])
        });
        match opened {
            Ok(()) => self.set(Phase::Opened(version), None),
            Err(error) => {
                tracing::warn!(%error, "the disk image was not opened");
                self.set(Phase::Ready(version), Some(Problem::Install));
            }
        }
    }
}

/// An in-memory file with `bytes`, sealed: nobody, this program included, can change it.
#[cfg(target_os = "linux")]
fn sealed(bytes: &[u8]) -> io::Result<std::fs::File> {
    use std::io::Write as _;

    use rustix::fs::{MemfdFlags, SealFlags, fcntl_add_seals, memfd_create};

    let flags = MemfdFlags::CLOEXEC | MemfdFlags::ALLOW_SEALING;
    let mut file = std::fs::File::from(memfd_create("device-center-update", flags)?);
    file.write_all(bytes)?;
    fcntl_add_seals(
        &file,
        SealFlags::WRITE | SealFlags::SHRINK | SealFlags::GROW | SealFlags::SEAL,
    )?;
    Ok(file)
}

/// Opens `url` in the user's browser.
pub(crate) fn open_url(launcher: &dyn Launcher, url: &str) -> io::Result<()> {
    if cfg!(windows) {
        let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
        let program = std::path::Path::new(&root).join("System32\\rundll32.exe");
        let args = ["url.dll,FileProtocolHandler", url].map(OsStr::new);
        launcher.start(&program, &args)
    } else {
        let program = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        launcher.start(std::path::Path::new(program), &[OsStr::new(url)])
    }
}
