//! The update check, the signature and the install, with a fake GitHub and a fake system. No
//! network. The signing key is made while the test runs and never written down.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::arithmetic_side_effects,
    reason = "tests may panic"
)]

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fmt::Write as _;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_core::{Clock, Timestamp};
#[cfg(any(windows, target_os = "linux"))]
use dc_update::Restart;
use dc_update::{
    Channel, Config, Engine, Http, Launcher, NetError, Output, Phase, Problem, Reply, Version,
};
use minisign::KeyPair;
use sha2::{Digest, Sha256};

const API: &str = "https://api.github.com/repos/DevanshChoubey/device-center/releases/latest";
const DL: &str = "https://github.com/DevanshChoubey/device-center/releases/download";
const HOUR: i64 = 3_600_000;

fn v(text: &str) -> Version {
    Version::parse(text).unwrap()
}

#[derive(Clone, Default)]
struct Net(Arc<Mutex<NetState>>);

#[derive(Default)]
struct NetState {
    /// url -> (status, location, body)
    answers: BTreeMap<String, (u16, Option<String>, Vec<u8>)>,
    asked: Vec<String>,
    down: bool,
}

impl Http for Net {
    fn get(&self, url: &str, _timeout: Duration) -> Result<Reply, NetError> {
        let mut state = self.0.lock().unwrap();
        state.asked.push(url.to_owned());
        if state.down {
            return Err(NetError::Transport("no network".to_owned()));
        }
        let (status, location, body) =
            state
                .answers
                .get(url)
                .cloned()
                .unwrap_or((404, None, Vec::new()));
        Ok(Reply {
            status,
            location,
            body: Box::new(Cursor::new(body)),
        })
    }
}

impl Net {
    fn serve(&self, url: impl Into<String>, body: impl Into<Vec<u8>>) {
        self.0
            .lock()
            .unwrap()
            .answers
            .insert(url.into(), (200, None, body.into()));
    }

    fn redirect(&self, url: impl Into<String>, to: &str) {
        self.0
            .lock()
            .unwrap()
            .answers
            .insert(url.into(), (302, Some(to.to_owned()), Vec::new()));
    }

    fn latest(&self, version: &str) {
        self.serve(
            API,
            format!(r#"{{"tag_name":"v{version}","draft":false,"prerelease":false}}"#),
        );
    }

    fn down(&self, down: bool) {
        self.0.lock().unwrap().down = down;
    }

    fn asked(&self) -> Vec<String> {
        self.0.lock().unwrap().asked.clone()
    }
}

/// What the fake system was asked to run, and what it answers.
#[derive(Clone, Default)]
struct System(Arc<Mutex<SystemState>>);

#[derive(Default)]
struct SystemState {
    ran: Vec<Vec<String>>,
    started: Vec<Vec<String>>,
    /// What `apt-get -s` prints.
    simulate: String,
    /// What `pkexec` ends with.
    pkexec: i32,
    /// The bytes behind the path `pkexec dpkg -i` was given, as they were then.
    installed: Option<Vec<u8>>,
}

fn words(program: &str, args: &[&OsStr]) -> Vec<String> {
    std::iter::once(program.to_owned())
        .chain(args.iter().map(|a| a.to_string_lossy().into_owned()))
        .collect()
}

impl Launcher for System {
    fn output(&self, program: &str, args: &[&OsStr]) -> io::Result<Output> {
        let mut state = self.0.lock().unwrap();
        state.ran.push(words(program, args));
        if program.ends_with("apt-get") {
            return Ok(Output {
                code: Some(0),
                stdout: state.simulate.clone(),
            });
        }
        if program.ends_with("pkexec") {
            state.installed = args.last().and_then(|p| std::fs::read(p).ok());
            return Ok(Output {
                code: Some(state.pkexec),
                stdout: String::new(),
            });
        }
        Ok(Output {
            code: Some(0),
            stdout: String::new(),
        })
    }

    fn start(&self, program: &Path, args: &[&OsStr]) -> io::Result<()> {
        self.0
            .lock()
            .unwrap()
            .started
            .push(words(&program.to_string_lossy(), args));
        Ok(())
    }
}

/// A signing key and the public half as the app holds it.
struct Key(KeyPair);

impl Key {
    fn new() -> Self {
        Self(KeyPair::generate_unencrypted_keypair().unwrap())
    }

    fn public(&self) -> String {
        self.0.pk.to_base64()
    }

    fn sign(&self, data: &[u8]) -> String {
        minisign::sign(
            Some(&self.0.pk),
            &self.0.sk,
            Cursor::new(data),
            Some("device-center test"),
            None,
        )
        .unwrap()
        .into_string()
    }
}

fn sums_of(files: &[(&str, &[u8])]) -> String {
    let mut sums = String::new();
    for (name, bytes) in files {
        for byte in Sha256::digest(bytes) {
            write!(sums, "{byte:02x}").unwrap();
        }
        writeln!(sums, "  {name}").unwrap();
    }
    sums
}

const PACKAGE: &[u8] = b"the new package";

fn deb(version: &str) -> String {
    format!("device-center_{version}_amd64.deb")
}

/// Publishes `version` with its `.deb`, signed by `key`.
fn publish(net: &Net, key: &Key, version: &str) {
    let name = deb(version);
    let sums = sums_of(&[(&name, PACKAGE)]);
    net.latest(version);
    net.serve(format!("{DL}/v{version}/SHA256SUMS"), sums.clone());
    net.serve(
        format!("{DL}/v{version}/SHA256SUMS.minisig"),
        key.sign(sums.as_bytes()),
    );
    net.serve(format!("{DL}/v{version}/{name}"), PACKAGE);
}

struct World {
    net: Net,
    system: System,
    clock: Clock,
    dir: tempfile::TempDir,
}

impl World {
    fn new() -> Self {
        let system = System::default();
        "Inst device-center [0.1.20] (0.1.21)\n".clone_into(&mut system.0.lock().unwrap().simulate);
        Self {
            net: Net::default(),
            system,
            clock: Clock::fixed(Timestamp::from_millis(1_800_000_000_000)),
            dir: tempfile::tempdir().unwrap(),
        }
    }

    fn engine(&self, channel: Channel, key: Option<String>, automatic: bool) -> Engine {
        Engine::new(
            Config {
                current: v("0.1.20"),
                channel,
                arch: "x86_64".to_owned(),
                public_key: key,
                state_dir: Some(self.dir.path().to_owned()),
                exe: PathBuf::from("/usr/bin/device-center"),
            },
            Box::new(self.net.clone()),
            Box::new(self.system.clone()),
            self.clock.clone(),
            automatic,
        )
    }

    fn downloads(&self) -> Vec<String> {
        let mut names = Vec::new();
        if let Ok(entries) = std::fs::read_dir(self.dir.path().join("updates")) {
            for entry in entries {
                names.push(entry.unwrap().file_name().to_string_lossy().into_owned());
            }
        }
        names.sort();
        names
    }

    fn pkexec_runs(&self) -> usize {
        let state = self.system.0.lock().unwrap();
        state
            .ran
            .iter()
            .filter(|r| r[0].ends_with("pkexec"))
            .count()
    }
}

#[test]
fn versions_are_read_strictly_and_compared_by_number() {
    assert!(v("0.1.10") > v("0.1.9"));
    assert!(v("1.0.0") > v("0.99.99"));
    assert_eq!(v("0.1.20"), v("0.1.20"));
    for bad in [
        "",
        "1",
        "1.2",
        "1.2.3.4",
        "1.2.3-rc1",
        "1.2.3+build",
        "01.2.3",
        "1.2.x",
        " 1.2.3",
        "+1.2.3",
        "1.2.99999999999",
        "v1.2.3",
    ] {
        assert_eq!(Version::parse(bad), None, "{bad:?}");
    }
    assert_eq!(Version::from_tag("v1.2.3"), Some(v("1.2.3")));
    assert_eq!(Version::from_tag("1.2.3"), None);
}

#[test]
fn only_a_higher_version_counts() {
    let world = World::new();
    for (latest, phase) in [
        ("0.1.20", Phase::UpToDate),
        ("0.1.19", Phase::UpToDate),
        ("0.2.0", Phase::Available(v("0.2.0"))),
    ] {
        world.net.latest(latest);
        let mut engine = world.engine(Channel::Manual, None, true);
        engine.check();
        assert_eq!(engine.status().phase, phase, "{latest}");
    }
}

#[test]
fn drafts_and_pre_releases_are_ignored_and_an_odd_answer_is_a_failed_check() {
    let world = World::new();
    for flags in [
        r#""draft":true,"prerelease":false"#,
        r#""draft":false,"prerelease":true"#,
    ] {
        world
            .net
            .serve(API, format!(r#"{{"tag_name":"v9.0.0",{flags}}}"#));
        let mut engine = world.engine(Channel::Manual, None, true);
        engine.check();
        assert_eq!(engine.status().phase, Phase::UpToDate, "{flags}");
    }
    for body in [
        "not json",
        "{}",
        r#"{"tag_name":"v9","draft":false,"prerelease":false}"#,
    ] {
        let world = World::new();
        world.net.serve(API, body);
        let mut engine = world.engine(Channel::Manual, None, true);
        engine.check();
        assert_eq!(engine.status().phase, Phase::CheckFailed, "{body}");
    }
}

#[test]
fn an_answer_that_is_too_long_is_refused() {
    let world = World::new();
    world.net.serve(API, vec![b' '; 2 * 1024 * 1024]);
    let mut engine = world.engine(Channel::Manual, None, true);
    engine.check();
    assert_eq!(engine.status().phase, Phase::CheckFailed);
}

#[test]
fn a_redirect_off_github_is_refused_and_never_asked() {
    for target in [
        "https://example.com/latest",
        "http://github.com/latest",
        "https://github.com.example.com/latest",
        "https://github.com@example.com/latest",
        "https://github.com:8443/latest",
    ] {
        let world = World::new();
        world.net.redirect(API, target);
        world.net.serve(
            target,
            r#"{"tag_name":"v9.0.0","draft":false,"prerelease":false}"#,
        );
        let mut engine = world.engine(Channel::Manual, None, true);
        engine.check();
        assert_eq!(engine.status().phase, Phase::CheckFailed, "{target}");
        assert_eq!(world.net.asked(), [API], "{target}");
    }
}

#[test]
fn a_redirect_to_githubs_file_hosts_is_followed() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    let file = "https://objects.githubusercontent.com/x/package";
    world
        .net
        .redirect(format!("{DL}/v0.1.21/{}", deb("0.1.21")), file);
    world.net.serve(file, PACKAGE);
    let mut engine = world.engine(Channel::Deb, Some(key.public()), true);
    engine.check();
    assert_eq!(engine.status().phase, Phase::Ready(v("0.1.21")));
}

#[test]
fn a_signed_release_is_downloaded_and_waits_for_the_click() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    let mut engine = world.engine(Channel::Deb, Some(key.public()), true);
    engine.check();
    assert_eq!(engine.status().phase, Phase::Ready(v("0.1.21")));
    assert_eq!(engine.status().problem, None);
    assert_eq!(
        world.downloads(),
        ["SHA256SUMS", "SHA256SUMS.minisig", &deb("0.1.21")]
    );
    assert_eq!(
        world.pkexec_runs(),
        0,
        "nothing is installed without a click"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = std::fs::metadata(world.dir.path().join("updates"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o700);
    }
}

/// Every way a download can be wrong: nothing becomes ready and nothing is run.
fn refused(change: impl FnOnce(&Net, &Key), why: &str) {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    change(&world.net, &key);
    let mut engine = world.engine(Channel::Deb, Some(key.public()), true);
    engine.check();
    assert_eq!(
        engine.status().phase,
        Phase::Available(v("0.1.21")),
        "{why}"
    );
    assert!(engine.status().problem.is_some(), "{why}");
    engine.install();
    assert_eq!(world.pkexec_runs(), 0, "{why}");
    assert!(!world.downloads().contains(&deb("0.1.21")), "{why}");
}

#[test]
fn a_wrong_missing_or_cut_off_signature_is_refused() {
    let sig = format!("{DL}/v0.1.21/SHA256SUMS.minisig");
    let sums = sums_of(&[(&deb("0.1.21"), PACKAGE)]);
    refused(
        |net, _| net.serve(&sig, Key::new().sign(sums.as_bytes())),
        "another key",
    );
    refused(|net, _| net.serve(&sig, Vec::new()), "empty");
    refused(
        |net, _| {
            net.0.lock().unwrap().answers.remove(&sig);
        },
        "missing",
    );
    refused(
        |net, key| {
            let mut text = key.sign(sums.as_bytes());
            text.truncate(text.len() / 2);
            net.serve(&sig, text);
        },
        "truncated",
    );
    refused(
        |net, key| net.serve(&sig, key.sign(b"something else")),
        "the signature of another file",
    );
}

#[test]
fn a_file_that_is_not_the_signed_one_is_refused() {
    refused(
        |net, _| net.serve(format!("{DL}/v0.1.21/{}", deb("0.1.21")), "another package"),
        "checksum",
    );
    refused(
        |net, key| {
            // The sums are changed to match the other file: the signature no longer does.
            let name = deb("0.1.21");
            let sums = sums_of(&[(&name, b"another package")]);
            net.serve(format!("{DL}/v0.1.21/SHA256SUMS"), sums);
            net.serve(format!("{DL}/v0.1.21/{name}"), "another package");
            let _ = key;
        },
        "edited sums",
    );
}

#[test]
fn an_old_signed_release_is_not_taken_for_a_newer_one() {
    refused(
        |net, key| {
            // Version 0.1.19's signed files, offered under the tag of 0.1.21.
            let old = sums_of(&[(&deb("0.1.19"), PACKAGE)]);
            net.serve(
                format!("{DL}/v0.1.21/SHA256SUMS.minisig"),
                key.sign(old.as_bytes()),
            );
            net.serve(format!("{DL}/v0.1.21/SHA256SUMS"), old);
        },
        "replay",
    );
}

#[test]
fn without_a_key_it_only_tells_and_never_installs() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    let mut engine = world.engine(Channel::Deb, None, true);
    engine.check();
    let status = engine.status();
    assert_eq!(status.phase, Phase::Available(v("0.1.21")));
    assert!(!status.installable);
    engine.download();
    engine.install();
    assert_eq!(world.net.asked(), [API], "nothing is downloaded");
    assert_eq!(
        world.system.0.lock().unwrap().ran,
        Vec::<Vec<String>>::new()
    );
    assert!(dc_update::PUBLIC_KEY.is_none(), "no key is committed yet");
    // The button opens the release page.
    engine.open_page();
    let started = world.system.0.lock().unwrap().started.clone();
    let page = "https://github.com/DevanshChoubey/device-center/releases/tag/v0.1.21";
    assert_eq!(started.len(), 1);
    assert!(started[0].iter().any(|w| w == page), "{started:?}");
}

#[test]
fn a_copy_that_something_else_updates_never_asks() {
    let world = World::new();
    world.net.latest("9.0.0");
    let mut engine = world.engine(Channel::Managed, Some(Key::new().public()), true);
    assert_eq!(engine.due_in(), None);
    engine.tick();
    engine.check();
    engine.download();
    engine.install();
    assert_eq!(world.net.asked(), Vec::<String>::new());
}

#[test]
fn the_switch_off_makes_no_request() {
    let world = World::new();
    world.net.latest("0.1.21");
    let mut engine = world.engine(Channel::Manual, None, false);
    assert_eq!(engine.due_in(), None);
    world.clock.advance(48 * HOUR);
    engine.tick();
    assert_eq!(world.net.asked(), Vec::<String>::new());
    // "Check now" is the user asking.
    engine.check();
    assert_eq!(world.net.asked(), [API]);
    engine.set_automatic(true);
    assert!(engine.due_in().is_some());
}

#[test]
fn it_checks_a_little_after_start_and_then_once_a_day_across_restarts() {
    let world = World::new();
    world.net.latest("0.1.20");
    let mut engine = world.engine(Channel::Manual, None, true);
    assert_eq!(engine.due_in(), Some(Duration::from_secs(30)));
    engine.tick();
    assert!(world.net.asked().is_empty(), "not at once");
    world.clock.advance(30_000);
    engine.tick();
    engine.tick();
    assert_eq!(world.net.asked().len(), 1);
    // Restart an hour later: nothing, and the last check is remembered.
    world.clock.advance(HOUR);
    let mut again = world.engine(Channel::Manual, None, true);
    assert_eq!(again.status().phase, Phase::UpToDate);
    assert!(again.status().last_checked.is_some());
    world.clock.advance(HOUR);
    again.tick();
    assert_eq!(world.net.asked().len(), 1);
    world.clock.advance(22 * HOUR);
    again.tick();
    assert_eq!(world.net.asked().len(), 2);
}

#[test]
fn a_failed_check_waits_a_day_too_and_keeps_what_was_found() {
    let world = World::new();
    world.net.latest("0.1.21");
    let mut engine = world.engine(Channel::Manual, None, true);
    engine.check();
    world.net.down(true);
    engine.check();
    assert_eq!(engine.status().phase, Phase::Available(v("0.1.21")));
    assert_eq!(engine.status().problem, Some(Problem::Check));
    assert!(engine.due_in().unwrap() > Duration::from_hours(23));
}

#[test]
fn each_new_version_is_told_once() {
    let world = World::new();
    world.net.latest("0.1.21");
    let mut engine = world.engine(Channel::Manual, None, true);
    engine.check();
    assert_eq!(engine.status().tell, Some(v("0.1.21")));
    engine.told(v("0.1.21"));
    assert_eq!(engine.status().tell, None);
    engine.check();
    assert_eq!(engine.status().tell, None);
    let again = world.engine(Channel::Manual, None, true);
    assert_eq!(again.status().tell, None);
    world.net.latest("0.1.22");
    engine.check();
    assert_eq!(engine.status().tell, Some(v("0.1.22")));
}

#[test]
fn a_verified_download_is_ready_again_after_a_restart_without_the_network() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    world.engine(Channel::Deb, Some(key.public()), true).check();
    world.net.down(true);
    let before = world.net.asked().len();
    let engine = world.engine(Channel::Deb, Some(key.public()), true);
    assert_eq!(engine.status().phase, Phase::Ready(v("0.1.21")));
    assert_eq!(world.net.asked().len(), before);
}

#[test]
fn a_new_download_deletes_the_old_ones() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    let mut engine = world.engine(Channel::Deb, Some(key.public()), true);
    engine.check();
    publish(&world.net, &key, "0.1.22");
    engine.check();
    assert_eq!(
        world.downloads(),
        ["SHA256SUMS", "SHA256SUMS.minisig", &deb("0.1.22")]
    );
}

#[cfg(target_os = "linux")]
#[test]
fn the_click_installs_the_checked_bytes_through_the_systems_prompt() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    let mut engine = world.engine(Channel::Deb, Some(key.public()), true);
    engine.check();
    engine.install();
    assert_eq!(engine.status().phase, Phase::Installed(v("0.1.21")));
    assert_eq!(
        engine.status().restart,
        Some(Restart::Relaunch(PathBuf::from("/usr/bin/device-center")))
    );
    let state = world.system.0.lock().unwrap();
    assert_eq!(state.installed.as_deref(), Some(PACKAGE));
    let pkexec = state.ran.iter().find(|r| r[0].ends_with("pkexec")).unwrap();
    assert_eq!(
        pkexec[..3],
        ["/usr/bin/pkexec", "/usr/bin/dpkg", "--install"]
    );
    assert!(pkexec[3].starts_with("/proc/"), "{pkexec:?}");
}

#[cfg(target_os = "linux")]
#[test]
fn a_file_changed_after_the_download_is_not_installed() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    let mut engine = world.engine(Channel::Deb, Some(key.public()), true);
    engine.check();
    std::fs::write(
        world.dir.path().join("updates").join(deb("0.1.21")),
        b"swapped",
    )
    .unwrap();
    engine.install();
    assert_eq!(world.pkexec_runs(), 0);
    assert_eq!(engine.status().phase, Phase::Available(v("0.1.21")));
    assert_eq!(engine.status().problem, Some(Problem::Verify));
}

#[cfg(target_os = "linux")]
#[test]
fn a_closed_password_prompt_leaves_it_ready_and_a_failure_says_so() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    let mut engine = world.engine(Channel::Deb, Some(key.public()), true);
    engine.check();
    world.system.0.lock().unwrap().pkexec = 126;
    engine.install();
    assert_eq!(engine.status().phase, Phase::Ready(v("0.1.21")));
    assert_eq!(engine.status().problem, None);
    world.system.0.lock().unwrap().pkexec = 1;
    engine.install();
    assert_eq!(engine.status().phase, Phase::Ready(v("0.1.21")));
    assert_eq!(engine.status().problem, Some(Problem::Install));
    assert_eq!(engine.status().restart, None);
}

#[cfg(target_os = "linux")]
#[test]
fn a_package_that_needs_other_packages_is_left_to_the_user() {
    let world = World::new();
    let key = Key::new();
    publish(&world.net, &key, "0.1.21");
    "Inst libnew (1.0)\nInst device-center [0.1.20] (0.1.21)\n"
        .clone_into(&mut world.system.0.lock().unwrap().simulate);
    let mut engine = world.engine(Channel::Deb, Some(key.public()), true);
    engine.check();
    engine.install();
    assert_eq!(world.pkexec_runs(), 0);
    assert_eq!(engine.status().problem, Some(Problem::Install));
}

#[cfg(windows)]
#[test]
fn the_click_starts_setup_and_asks_the_app_to_close() {
    let world = World::new();
    let key = Key::new();
    let name = "device-center-0.1.21-x86_64-pc-windows-msvc-setup.exe";
    publish(&world.net, &key, "0.1.21");
    let sums = sums_of(&[(name, PACKAGE)]);
    world.net.serve(
        format!("{DL}/v0.1.21/SHA256SUMS.minisig"),
        key.sign(sums.as_bytes()),
    );
    world.net.serve(format!("{DL}/v0.1.21/SHA256SUMS"), sums);
    world.net.serve(format!("{DL}/v0.1.21/{name}"), PACKAGE);
    let mut engine = world.engine(Channel::WindowsSetup, Some(key.public()), true);
    engine.check();
    engine.install();
    assert_eq!(engine.status().restart, Some(Restart::Quit));
    let started = world.system.0.lock().unwrap().started.clone();
    assert!(started[0][0].ends_with(name));
    assert!(started[0].contains(&"/RESTARTAPP=1".to_owned()));
}
