//! macOS: puts the app of a verified disk image in the place of the installed one. Everything is
//! prepared and checked beside it first; then old and new change places in one step, so there is
//! never a moment without an app.

use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use rustix::fs::{CWD, RenameFlags, renameat_with};

use crate::channel::app_bundle;
use crate::{Launcher, Version, store};

/// `packaging/macos/Info.plist`.
const IDENTIFIER: &str = "me.devanshchoubey.device-center";
/// The app in the disk image (`packaging/macos/package.sh`).
const APP: &str = "Device Center.app";
/// Beside the installed app, so on its volume.
const STAGING: &str = ".device-center-update";

/// Replaces the app that `exe` is in, of version `current`, by `version` from the disk image
/// `dmg`. Gives the program to start. After an error the installed app is as it was.
pub(crate) fn replace(
    launcher: &dyn Launcher,
    exe: &Path,
    current: Version,
    version: Version,
    dmg: &Path,
) -> io::Result<PathBuf> {
    let exe = fs::canonicalize(exe)?;
    let bundle = app_bundle(&exe).ok_or_else(|| io::Error::other("not in an app"))?;
    // The user may have put another version there by hand since this copy started.
    is_ours(launcher, bundle, current)?;
    let staging = Staging::make(launcher, bundle.with_file_name(STAGING))?;
    let new = staging.take_out(dmg)?;
    run(
        launcher,
        "/usr/bin/codesign",
        &[
            OsStr::new("--verify"),
            OsStr::new("--deep"),
            OsStr::new("--strict"),
            new.as_os_str(),
        ],
    )?;
    is_ours(launcher, &new, version)?;
    renameat_with(CWD, &new, CWD, bundle, RenameFlags::EXCHANGE)?;
    // `staging` now holds the old app, and goes away with it.
    Ok(exe)
}

/// Runs a program that must succeed, and gives what it printed.
fn run(launcher: &dyn Launcher, program: &str, args: &[&OsStr]) -> io::Result<String> {
    let out = launcher.output(program, args)?;
    if out.code == Some(0) {
        Ok(out.stdout)
    } else {
        let code = out.code;
        Err(io::Error::other(format!("{program} ended with {code:?}")))
    }
}

/// Checks that `bundle` is Device Center in this version, by its Info.plist.
fn is_ours(launcher: &dyn Launcher, bundle: &Path, version: Version) -> io::Result<()> {
    let plist = bundle.join("Contents/Info.plist");
    let version = version.to_string();
    for (question, expected) in [
        ("Print :CFBundleIdentifier", IDENTIFIER),
        ("Print :CFBundleShortVersionString", &version),
    ] {
        let args = [OsStr::new("-c"), OsStr::new(question), plist.as_os_str()];
        let answer = run(launcher, "/usr/libexec/PlistBuddy", &args)?;
        if answer.trim_end_matches('\n') != expected {
            return Err(io::Error::other("another app, or another version"));
        }
    }
    Ok(())
}

/// The folder an update is prepared in, closed to other users. Removed when dropped.
struct Staging<'a> {
    launcher: &'a dyn Launcher,
    path: PathBuf,
}

impl<'a> Staging<'a> {
    fn make(launcher: &'a dyn Launcher, path: PathBuf) -> io::Result<Self> {
        // What a run that crashed left.
        clear(launcher, &path)?;
        store::private_builder().create(&path)?;
        Ok(Self { launcher, path })
    }

    /// Copies the app out of the disk image.
    fn take_out(&self, dmg: &Path) -> io::Result<PathBuf> {
        let mount = self.path.join("image");
        store::private_builder().create(&mount)?;
        let options = [
            "attach",
            "-readonly",
            "-nobrowse",
            "-noautoopen",
            "-mountpoint",
        ];
        let mut args = options.map(OsStr::new).to_vec();
        args.extend([mount.as_os_str(), dmg.as_os_str()]);
        run(self.launcher, "/usr/bin/hdiutil", &args)?;
        let new = self.path.join(APP);
        // No quarantine mark comes along from an image that was marked for the other way.
        let from = mount.join(APP);
        let args = [OsStr::new("--noqtn"), from.as_os_str(), new.as_os_str()];
        run(self.launcher, "/usr/bin/ditto", &args)?;
        detach(self.launcher, &mount)?;
        Ok(new)
    }
}

impl Drop for Staging<'_> {
    fn drop(&mut self) {
        if let Err(error) = clear(self.launcher, &self.path) {
            tracing::warn!(%error, "the folder of the update was not removed");
        }
    }
}

fn detach(launcher: &dyn Launcher, mount: &Path) -> io::Result<()> {
    let words = [OsStr::new("detach"), mount.as_os_str()];
    run(launcher, "/usr/bin/hdiutil", &words)
        .or_else(|_| {
            let words = [words[0], OsStr::new("-force"), words[1]];
            run(launcher, "/usr/bin/hdiutil", &words)
        })
        .map(drop)
}

/// Removes the staging folder and what is in it, following no link and deleting nothing on a
/// disk image that is still mounted there.
fn clear(launcher: &dyn Launcher, path: &Path) -> io::Result<()> {
    let is_folder = |path: &Path| fs::symlink_metadata(path).map(|m| m.is_dir());
    match is_folder(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e),
        Ok(false) => return fs::remove_file(path),
        Ok(true) => {}
    }
    let mount = path.join("image");
    // Only an empty folder with nothing mounted on it can be removed this way.
    if is_folder(&mount).unwrap_or(false) && fs::remove_dir(&mount).is_err() {
        detach(launcher, &mount)?;
        fs::remove_dir(&mount)?;
    }
    fs::remove_dir_all(path)
}
