//! How this copy was installed, which decides what it may do. Decided by what the installer
//! left, never guessed from a name alone: when unsure, the app only tells.

use std::path::{Path, PathBuf};

use crate::Version;

/// The file the release's `.deb` carries (`packaging/linux/package.sh`). A distribution's own
/// package, built from source, has none.
pub const DEB_MARKER: &str = "/usr/share/device-center/installed-from";
/// What the marker says.
pub const DEB_MARKER_TEXT: &str = "github-release-deb";

/// How this copy was installed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    /// Flatpak, Snap, AUR, a distribution's package: something else updates it. No network.
    Managed,
    /// An unpacked archive or a build from source: told about new versions, no more.
    Manual,
    /// The release's `.deb`.
    Deb,
    /// The Windows setup program.
    WindowsSetup,
    /// The app from the `.dmg`.
    MacApp,
}

impl Channel {
    /// Whether this copy may ask GitHub at all.
    #[must_use]
    pub fn may_check(self) -> bool {
        match self {
            Self::Managed => false,
            Self::Manual | Self::Deb | Self::WindowsSetup | Self::MacApp => true,
        }
    }

    /// The release file that installs `version` here (`arch` as Rust names it), if this copy can
    /// install one.
    #[must_use]
    pub fn file_name(self, version: Version, arch: &str) -> Option<String> {
        match (self, arch) {
            (Self::Deb, "x86_64") => Some(format!("device-center_{version}_amd64.deb")),
            (Self::Deb, "aarch64") => Some(format!("device-center_{version}_arm64.deb")),
            (Self::WindowsSetup, "x86_64") => Some(format!(
                "device-center-{version}-x86_64-pc-windows-msvc-setup.exe"
            )),
            (Self::MacApp, "x86_64" | "aarch64") => {
                Some(format!("device-center-{version}-{arch}-apple-darwin.dmg"))
            }
            (Self::Managed | Self::Manual | Self::Deb | Self::WindowsSetup | Self::MacApp, _) => {
                None
            }
        }
    }
}

/// The system the copy runs on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Os {
    /// Linux.
    Linux,
    /// Windows.
    Windows,
    /// macOS.
    Mac,
}

/// What was found about this copy.
#[derive(Debug, Clone)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "independent findings, not states of one thing"
)]
pub struct Facts {
    /// The system.
    pub os: Os,
    /// The running program, links followed.
    pub exe: PathBuf,
    /// Inside Flatpak (`/.flatpak-info` or `FLATPAK_ID`) or Snap (`SNAP`).
    pub sandboxed: bool,
    /// dpkg's list of the files of the package `device-center`, when it has one.
    pub dpkg_files: Option<String>,
    /// [`DEB_MARKER`] says [`DEB_MARKER_TEXT`].
    pub deb_marker: bool,
    /// The setup program's `unins000.exe` is beside the program.
    pub uninstaller: bool,
    /// Homebrew keeps a cask of the app.
    pub cask: bool,
}

/// Which channel the facts show.
#[must_use]
pub fn channel(facts: &Facts) -> Channel {
    if facts.sandboxed {
        return Channel::Managed;
    }
    match facts.os {
        Os::Linux => linux(facts),
        Os::Windows if facts.uninstaller => Channel::WindowsSetup,
        Os::Mac if facts.cask => Channel::Managed,
        Os::Mac if in_app_bundle(&facts.exe) => Channel::MacApp,
        Os::Windows | Os::Mac => Channel::Manual,
    }
}

fn linux(facts: &Facts) -> Channel {
    let exe = &facts.exe;
    if exe.starts_with("/nix/store") || exe.starts_with("/gnu/store") {
        return Channel::Managed;
    }
    // `/usr/local` and everything outside `/usr` is where people put things by hand.
    if !exe.starts_with("/usr") || exe.starts_with("/usr/local") {
        return Channel::Manual;
    }
    let owned = facts
        .dpkg_files
        .as_deref()
        .is_some_and(|files| files.lines().any(|line| Path::new(line) == exe));
    if owned && facts.deb_marker {
        Channel::Deb
    } else {
        Channel::Managed
    }
}

fn in_app_bundle(exe: &Path) -> bool {
    let mut up = exe.ancestors().skip(1);
    up.next().is_some_and(|d| d.ends_with("Contents/MacOS"))
        && up
            .nth(1)
            .is_some_and(|d| d.extension().is_some_and(|e| e == "app"))
}

/// The facts of this computer about the program `exe`. Reads files: not for the UI thread.
#[must_use]
pub fn facts(exe: &Path) -> Facts {
    let os = if cfg!(windows) {
        Os::Windows
    } else if cfg!(target_os = "macos") {
        Os::Mac
    } else {
        Os::Linux
    };
    let exe = std::fs::canonicalize(exe).unwrap_or_else(|_| exe.to_owned());
    let set = |name| std::env::var_os(name).is_some_and(|v| !v.is_empty());
    let sandboxed = Path::new("/.flatpak-info").is_file() || set("FLATPAK_ID") || set("SNAP");
    let dpkg_files = ["", ":amd64", ":arm64"].iter().find_map(|arch| {
        std::fs::read_to_string(format!("/var/lib/dpkg/info/device-center{arch}.list")).ok()
    });
    let deb_marker =
        std::fs::read_to_string(DEB_MARKER).is_ok_and(|text| text.trim() == DEB_MARKER_TEXT);
    let uninstaller = exe.with_file_name("unins000.exe").is_file();
    let cask = ["/opt/homebrew/Caskroom", "/usr/local/Caskroom"]
        .iter()
        .any(|root| Path::new(root).join("device-center").is_dir());
    Facts {
        os,
        exe,
        sandboxed,
        dpkg_files,
        deb_marker,
        uninstaller,
        cask,
    }
}
