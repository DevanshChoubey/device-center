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
        app_package: false,
        cask: false,
        replaceable: true,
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
    win.app_package = true;
    assert_eq!(channel(&win), Channel::Managed, "the Microsoft Store");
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
fn an_app_package_is_known_by_the_manifest_beside_the_program() {
    let dir = tempfile::tempdir().unwrap();
    let exe = dir.path().join("dcx.exe");
    std::fs::write(&exe, "x").unwrap();
    assert!(!dc_update::facts(&exe).app_package);
    std::fs::write(dir.path().join("AppxManifest.xml"), "<Package/>").unwrap();
    assert!(dc_update::facts(&exe).app_package);
}

#[test]
fn a_mac_app_that_cannot_replace_itself_is_dragged_by_the_user() {
    const EXE: &str = "Device Center.app/Contents/MacOS/device-center";
    let mut mac = facts(Os::Mac, &format!("/Applications/{EXE}"));
    mac.replaceable = false;
    assert_eq!(channel(&mac), Channel::MacDrag, "another user's app");
    mac.cask = true;
    assert_eq!(channel(&mac), Channel::Managed);
    for folder in [
        "/Volumes/Device Center 0.1.21",
        "/private/var/folders/ab/T/AppTranslocation/1F2E-3D/d",
    ] {
        let mac = facts(Os::Mac, &format!("{folder}/{EXE}"));
        assert_eq!(channel(&mac), Channel::MacDrag, "{folder}");
    }
    let mac = facts(Os::Mac, &format!("/Users/a/Applications/{EXE}"));
    assert_eq!(channel(&mac), Channel::MacApp);
    assert!(Channel::MacDrag.may_check());
}

#[cfg(unix)]
#[test]
fn a_bundle_is_replaceable_when_its_folder_can_be_written() {
    use std::os::unix::fs::PermissionsExt as _;

    let dir = tempfile::tempdir().unwrap();
    let programs = dir.path().join("Device Center.app/Contents/MacOS");
    std::fs::create_dir_all(&programs).unwrap();
    let exe = programs.join("device-center");
    std::fs::write(&exe, "x").unwrap();
    assert!(dc_update::facts(&exe).replaceable);
    let outside = dir.path().join("device-center");
    std::fs::write(&outside, "x").unwrap();
    assert!(!dc_update::facts(&outside).replaceable, "not in a bundle");

    let mode = |mode| {
        let mode = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(dir.path(), mode).unwrap();
    };
    mode(0o555);
    // Root may write anywhere, so this half says something only for other users.
    let closed = std::fs::write(dir.path().join("probe"), "x").is_err();
    assert_eq!(dc_update::facts(&exe).replaceable, !closed);
    mode(0o755);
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
    assert_eq!(
        name(Channel::MacDrag, "x86_64").as_deref(),
        Some("device-center-0.1.21-x86_64-apple-darwin.dmg")
    );
    assert_eq!(name(Channel::MacDrag, "riscv64"), None);
    assert_eq!(name(Channel::Manual, "x86_64"), None);
    assert_eq!(name(Channel::Managed, "x86_64"), None);
    assert_eq!(name(Channel::Deb, "riscv64"), None);
}
