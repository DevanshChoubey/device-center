//! How a copy was installed, from what the installer left.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests may panic"
)]

use std::path::PathBuf;

use dc_update::{Channel, Facts, Os, Version, channel};

fn facts(os: Os, exe: &str) -> Facts {
    Facts {
        os,
        exe: PathBuf::from(exe),
        sandboxed: false,
        dpkg_files: None,
        deb_marker: false,
        uninstaller: false,
        cask: false,
    }
}

#[test]
fn linux_is_the_release_deb_only_with_dpkgs_list_and_our_marker() {
    let mut f = facts(Os::Linux, "/usr/bin/device-center");
    assert_eq!(channel(&f), Channel::Managed, "pacman, rpm, a distribution");
    f.dpkg_files = Some("/usr/bin\n/usr/bin/device-center\n".to_owned());
    assert_eq!(channel(&f), Channel::Managed, "a distribution's own .deb");
    f.deb_marker = true;
    assert_eq!(channel(&f), Channel::Deb);
    f.sandboxed = true;
    assert_eq!(channel(&f), Channel::Managed, "flatpak");
    for exe in ["/home/a/device-center", "/opt/dc/dcx", "/usr/local/bin/dcx"] {
        assert_eq!(channel(&facts(Os::Linux, exe)), Channel::Manual, "{exe}");
    }
    let nix = facts(Os::Linux, "/nix/store/abc/bin/device-center");
    assert_eq!(channel(&nix), Channel::Managed);
}

#[test]
fn windows_and_macos() {
    let mut win = facts(Os::Windows, "C:/x/device-center.exe");
    assert_eq!(channel(&win), Channel::Manual, "the .zip");
    win.uninstaller = true;
    assert_eq!(channel(&win), Channel::WindowsSetup);
    let mut mac = facts(
        Os::Mac,
        "/Applications/Device Center.app/Contents/MacOS/device-center",
    );
    assert_eq!(channel(&mac), Channel::MacApp);
    mac.cask = true;
    assert_eq!(channel(&mac), Channel::Managed);
    assert_eq!(
        channel(&facts(Os::Mac, "/usr/local/bin/dcx")),
        Channel::Manual
    );
}

#[test]
fn the_file_names_are_the_releases_own() {
    let v = Version::parse("0.1.21").unwrap();
    let name = |c: Channel, arch| c.file_name(v, arch);
    assert_eq!(
        name(Channel::Deb, "aarch64").as_deref(),
        Some("device-center_0.1.21_arm64.deb")
    );
    assert_eq!(
        name(Channel::WindowsSetup, "x86_64").as_deref(),
        Some("device-center-0.1.21-x86_64-pc-windows-msvc-setup.exe")
    );
    assert_eq!(
        name(Channel::MacApp, "aarch64").as_deref(),
        Some("device-center-0.1.21-aarch64-apple-darwin.dmg")
    );
    assert_eq!(name(Channel::Manual, "x86_64"), None);
    assert_eq!(name(Channel::Managed, "x86_64"), None);
    assert_eq!(name(Channel::Deb, "riscv64"), None);
}
