//! This computer's system and its version, for the head of a report.

use std::fs;

/// The system the app runs on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct System {
    /// Its name and version: `macOS 15.2`, `Windows 10.0.26100`, `Ubuntu 24.04`.
    pub name: String,
    /// The processor family the app was built for.
    pub processor: &'static str,
}

impl Default for System {
    fn default() -> Self {
        Self {
            name: format!("{} (version not known)", plain_name()),
            processor: std::env::consts::ARCH,
        }
    }
}

fn plain_name() -> &'static str {
    match std::env::consts::OS {
        "macos" => "macOS",
        "windows" => "Windows",
        "linux" => "Linux",
        other => other,
    }
}

impl System {
    /// Reads it from the system's own files. It may block for a moment, so never call it on a UI
    /// thread.
    #[must_use]
    pub fn read() -> Self {
        crate::ui_guard::may_block("System::read");
        let name = if cfg!(target_os = "macos") {
            fs::read_to_string("/System/Library/CoreServices/SystemVersion.plist")
                .ok()
                .and_then(|text| macos_version(&text))
                .map(|v| format!("macOS {v}"))
        } else if cfg!(target_os = "windows") {
            dc_transport::system_version().map(|v| format!("Windows {v}"))
        } else {
            linux()
        };
        name.map_or_else(Self::default, |name| Self {
            name,
            ..Self::default()
        })
    }
}

/// `ProductVersion` of macOS's `SystemVersion.plist`.
fn macos_version(plist: &str) -> Option<String> {
    let (_, after) = plist.split_once("<key>ProductVersion</key>")?;
    let (_, value) = after.split_once("<string>")?;
    let (version, _) = value.split_once("</string>")?;
    numbers(version)
}

/// The leading digits and dots of `text`: whoever built a system can put a name behind them.
fn numbers(text: &str) -> Option<String> {
    let version: String = text
        .trim()
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .take(24)
        .collect();
    let version = version.trim_matches('.');
    (!version.is_empty()).then(|| version.to_owned())
}

/// The distribution and the kernel. In a sandbox the distribution's own file is under `/run/host`.
fn linux() -> Option<String> {
    let release = ["/run/host/os-release", "/etc/os-release"]
        .iter()
        .find_map(|path| fs::read_to_string(path).ok());
    let kernel = fs::read_to_string("/proc/sys/kernel/osrelease")
        .ok()
        .and_then(|text| numbers(&text));
    linux_name(release.as_deref(), kernel.as_deref())
}

fn linux_name(release: Option<&str>, kernel: Option<&str>) -> Option<String> {
    let field = |key: &str| {
        release?
            .lines()
            .filter_map(|line| line.split_once('='))
            .find(|(k, _)| *k == key)
            .map(|(_, value)| value.trim_matches(['"', '\'']))
    };
    // `ID` is a fixed lower-case word of the distribution; `NAME` and `PRETTY_NAME` can be anything.
    let id = field("ID").filter(|id| {
        id.len() <= 24
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || "-_.".contains(c))
    });
    let version = field("VERSION_ID").and_then(numbers);
    let name = [
        Some("Linux".to_owned()),
        id.map(str::to_owned),
        version,
        kernel.map(|k| format!("kernel {k}")),
    ];
    let known = id.is_some() || kernel.is_some();
    known.then(|| name.into_iter().flatten().collect::<Vec<_>>().join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_of_macos_is_read_from_its_own_file() {
        // derived-doc: the file and its key are what CPython v3.13.0 `Lib/platform.py:460-471` reads
        // the version from, read 2026-12-23; the text is a property list as Apple writes one.
        let plist = "<dict>\n<key>ProductName</key>\n<string>macOS</string>\n\
                     <key>ProductVersion</key>\n<string>15.2</string>\n</dict>";
        assert_eq!(macos_version(plist).as_deref(), Some("15.2"));
        assert_eq!(macos_version("<dict></dict>"), None);
    }

    #[test]
    fn a_linux_system_is_named_without_what_its_owner_may_have_written() {
        // derived-doc: systemd v257 `man/os-release.xml` (`ID`, `VERSION_ID`), read 2026-12-23.
        let release = "NAME=\"Min's Linux\"\nID=ubuntu\nVERSION_ID=\"24.04\"\n";
        assert_eq!(
            linux_name(Some(release), Some("6.8.0")).as_deref(),
            Some("Linux ubuntu 24.04 kernel 6.8.0")
        );
        assert_eq!(numbers("6.8.0-min-laptop+").as_deref(), Some("6.8.0"));
        assert_eq!(
            linux_name(Some("ID=\"Min's own\""), Some("6.8")).as_deref(),
            Some("Linux kernel 6.8")
        );
        assert_eq!(linux_name(None, None), None);
    }

    #[test]
    fn this_computer_has_a_system() {
        let system = System::read();
        assert_ne!(system.name, "");
        assert_eq!(system.processor, std::env::consts::ARCH);
    }
}
