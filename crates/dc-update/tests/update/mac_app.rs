//! The macOS app replaces itself: the swap on real folders, with fakes of the system's programs
//! that do the same to files. The last test uses the real programs, and runs on macOS only.

use std::fs;
use std::os::unix::fs::PermissionsExt as _;

use super::*;

const ID: &str = "me.devanshchoubey.device-center";
const EXE: &str = "Contents/MacOS/device-center";
const PLIST: &str = "Contents/Info.plist";
const STAGING: &str = ".device-center-update";
const DMG: &str = "device-center-0.1.21-x86_64-apple-darwin.dmg";

/// A made-up app: its "Info.plist" is two lines, the identifier and the version.
fn write_app(app: &Path, id: &str, version: &str) {
    fs::create_dir_all(app.join("Contents/MacOS")).unwrap();
    fs::write(app.join(PLIST), format!("{id}\n{version}")).unwrap();
    fs::write(app.join(EXE), format!("program {version}")).unwrap();
}

fn program(app: &Path) -> String {
    fs::read_to_string(app.join(EXE)).unwrap()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The Mac's programs, on real folders. "Mounting" fills the mount point, "detaching" empties it.
#[derive(Clone)]
struct Mac(Arc<Mutex<MacState>>);

struct MacState {
    /// The installed app, which must be there and whole whenever a program runs.
    app: PathBuf,
    /// The identifier and version of the app in the disk image; `None`: an image without it.
    image: Option<(String, String)>,
    /// The step that ends with 1, after it did its work.
    fails: &'static str,
    /// The step that cannot be started at all.
    missing: &'static str,
    /// Removes the checked copy at the last moment, so the swap itself fails.
    lose_copy: bool,
    ran: Vec<Vec<String>>,
    started: Vec<Vec<String>>,
}

impl Mac {
    /// The name of the step a command is.
    fn step(words: &[String]) -> &'static str {
        let has = |w: &str| words.iter().any(|x| x == w);
        match words[0].as_str() {
            "/usr/bin/hdiutil" if has("attach") => "attach",
            "/usr/bin/hdiutil" if has("-force") => "force",
            "/usr/bin/hdiutil" if has("detach") => "detach",
            "/usr/bin/ditto" => "copy",
            "/usr/bin/codesign" => "signature",
            "/usr/libexec/PlistBuddy" => "plist",
            "/usr/bin/xattr" => "mark",
            other => panic!("unexpected program {other}"),
        }
    }

    fn work(state: &MacState, step: &str, words: &[String]) -> (i32, String) {
        let last = PathBuf::from(words.last().unwrap());
        match step {
            "attach" => {
                let at = words.iter().position(|w| w == "-mountpoint").unwrap() + 1;
                let mount = Path::new(&words[at]);
                let mode = fs::metadata(mount.parent().unwrap())
                    .unwrap()
                    .permissions()
                    .mode();
                assert_eq!(mode & 0o777, 0o700, "closed to other users");
                assert_eq!(fs::read(last).unwrap(), PACKAGE);
                if let Some((id, version)) = &state.image {
                    write_app(&mount.join("Device Center.app"), id, version);
                }
                fs::write(mount.join("dcx"), "dcx").unwrap();
            }
            "detach" | "force" => {
                for entry in fs::read_dir(last).unwrap() {
                    let path = entry.unwrap().path();
                    if path.is_dir() {
                        fs::remove_dir_all(path).unwrap();
                    } else {
                        fs::remove_file(path).unwrap();
                    }
                }
            }
            "copy" => {
                let from = Path::new(&words[words.len() - 2]);
                if !from.exists() {
                    return (1, String::new());
                }
                copy(from, &last);
            }
            "plist" => {
                let text = fs::read_to_string(&last).unwrap();
                let (id, version) = text.split_once('\n').unwrap();
                let value = match words[2].as_str() {
                    "Print :CFBundleIdentifier" => id,
                    "Print :CFBundleShortVersionString" => version,
                    other => panic!("unexpected question {other}"),
                };
                if state.lose_copy
                    && value == version
                    && last.components().any(|c| c.as_os_str() == STAGING)
                {
                    fs::remove_dir_all(last.parent().unwrap().parent().unwrap()).unwrap();
                }
                return (0, format!("{value}\n"));
            }
            _ => {}
        }
        (0, String::new())
    }
}

impl Launcher for Mac {
    fn output(&self, program: &str, args: &[&OsStr]) -> io::Result<Output> {
        let mut state = self.0.lock().unwrap();
        let words = words(program, args);
        assert_eq!(super::mac_app::program(&state.app), "program 0.1.20");
        let step = Self::step(&words);
        state.ran.push(words.clone());
        if step == state.missing {
            return Err(io::Error::from(io::ErrorKind::NotFound));
        }
        // A stuck image cannot be detached: nothing of it goes away.
        let stuck = state.fails == "detach both" && matches!(step, "detach" | "force");
        let (code, stdout) = if stuck {
            (1, String::new())
        } else if state.fails == "detach" && step == "detach" {
            (16, String::new())
        } else {
            Self::work(&state, step, &words)
        };
        Ok(Output {
            code: Some(if step == state.fails { 1 } else { code }),
            stdout,
        })
    }

    fn start(&self, program: &Path, args: &[&OsStr]) -> io::Result<()> {
        let words = words(&program.to_string_lossy(), args);
        self.0.lock().unwrap().started.push(words);
        Ok(())
    }
}

/// A Mac with 0.1.20 installed, and 0.1.21 downloaded and checked.
struct Desk {
    world: World,
    mac: Mac,
    apps: tempfile::TempDir,
    app: PathBuf,
}

/// Publishes 0.1.21 with this disk image, signed by `key`.
fn publish_dmg(net: &Net, key: &Key, name: &str, dmg: &[u8]) {
    let sums = sums_of(&[(name, dmg)]);
    net.latest("0.1.21");
    net.serve(
        format!("{DL}/v0.1.21/SHA256SUMS.minisig"),
        key.sign(sums.as_bytes()),
    );
    net.serve(format!("{DL}/v0.1.21/SHA256SUMS"), sums);
    net.serve(format!("{DL}/v0.1.21/{name}"), dmg);
}

fn engine_of(
    world: &World,
    channel: Channel,
    app: &Path,
    arch: &str,
    launcher: Box<dyn Launcher>,
) -> Engine {
    let key = Key::new();
    let name = format!("device-center-0.1.21-{arch}-apple-darwin.dmg");
    let dmg = world.net.0.lock().unwrap().answers.get("dmg").cloned();
    publish_dmg(
        &world.net,
        &key,
        &name,
        &dmg.map_or_else(|| PACKAGE.to_vec(), |(_, _, bytes)| bytes),
    );
    let mut engine = Engine::new(
        Config {
            current: v("0.1.20"),
            channel,
            arch: arch.to_owned(),
            public_key: Some(key.public()),
            state_dir: Some(world.dir.path().to_owned()),
            exe: app.join(EXE),
        },
        Box::new(world.net.clone()),
        launcher,
        world.clock.clone(),
        true,
    );
    engine.check();
    assert_eq!(engine.status().phase, Phase::Ready(v("0.1.21")));
    engine
}

impl Desk {
    fn named(name: &str) -> Self {
        let apps = tempfile::tempdir().unwrap();
        // macOS keeps its temporary folder behind a link.
        let app = fs::canonicalize(apps.path()).unwrap().join(name);
        write_app(&app, ID, "0.1.20");
        let mac = Mac(Arc::new(Mutex::new(MacState {
            app: app.clone(),
            image: Some((ID.to_owned(), "0.1.21".to_owned())),
            fails: "",
            missing: "",
            lose_copy: false,
            ran: Vec::new(),
            started: Vec::new(),
        })));
        Self {
            world: World::new(),
            mac,
            apps,
            app,
        }
    }

    fn new() -> Self {
        Self::named("Device Center.app")
    }

    fn state(&self) -> std::sync::MutexGuard<'_, MacState> {
        self.mac.0.lock().unwrap()
    }

    fn engine(&self, channel: Channel) -> Engine {
        let mac = Box::new(self.mac.clone());
        engine_of(&self.world, channel, &self.app, "x86_64", mac)
    }

    fn staging(&self) -> PathBuf {
        self.app.with_file_name(STAGING)
    }

    /// What is in the folder of the app.
    fn apps(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(self.apps.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn assert_installed(&self, engine: &Engine) {
        assert_eq!(engine.status().phase, Phase::Installed(v("0.1.21")));
        assert_eq!(engine.status().problem, None);
        assert_eq!(
            engine.status().restart,
            Some(Restart::Relaunch(self.app.join(EXE)))
        );
        assert_eq!(program(&self.app), "program 0.1.21");
        let name = self.app.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(self.apps(), [name], "nothing is left behind");
    }

    /// The app is as it was, and the disk image was marked and opened for the user.
    fn assert_fell_back(&self, engine: &Engine, why: &str) {
        assert_eq!(engine.status().phase, Phase::Opened(v("0.1.21")), "{why}");
        assert_eq!(engine.status().restart, None, "{why}");
        assert_eq!(program(&self.app), "program 0.1.20", "{why}");
        let state = self.state();
        let dmg = fs::canonicalize(self.world.dir.path()).unwrap();
        let dmg = dmg.join("updates").join(DMG);
        let opened = &state.started;
        assert_eq!(opened.len(), 1, "{why}");
        assert_eq!(opened[0][0], "/usr/bin/open", "{why}");
        assert_eq!(fs::canonicalize(&opened[0][1]).unwrap(), dmg, "{why}");
        assert_eq!(state.ran.iter().filter(|r| marks(r)).count(), 1, "{why}");
    }
}

fn marks(run: &[String]) -> bool {
    run.iter().any(|w| w == "com.apple.quarantine")
}

#[test]
fn the_click_swaps_the_app_and_asks_for_a_restart() {
    let desk = Desk::new();
    let mut engine = desk.engine(Channel::MacApp);
    assert!(desk.state().ran.is_empty(), "nothing before the click");
    engine.install();
    desk.assert_installed(&engine);
    assert_eq!(desk.world.downloads(), Vec::<String>::new());
    let state = desk.state();
    assert!(state.started.is_empty(), "the disk image is not opened");
    assert!(!state.ran.iter().any(|r| marks(r)), "no quarantine mark");
    let run = |step| {
        let mut runs = state.ran.iter().filter(|r| Mac::step(r) == step);
        let run = runs.next().unwrap()[1..].join(" ");
        assert!(runs.next().is_none(), "{step} twice");
        run
    };
    let staging = desk.staging().display().to_string();
    let attach = run("attach");
    let options = format!("attach -readonly -nobrowse -noautoopen -mountpoint {staging}/image ");
    assert!(attach.starts_with(&options), "{attach}");
    assert_eq!(
        run("copy"),
        format!("--noqtn {staging}/image/Device Center.app {staging}/Device Center.app")
    );
    assert_eq!(run("detach"), format!("detach {staging}/image"));
    assert_eq!(
        run("signature"),
        format!("--verify --deep --strict {staging}/Device Center.app")
    );
}

#[test]
fn the_app_keeps_the_name_the_user_gave_it() {
    let desk = Desk::named("My headphones $(x).app");
    let mut engine = desk.engine(Channel::MacApp);
    engine.install();
    desk.assert_installed(&engine);
}

#[test]
fn a_step_that_fails_leaves_the_app_and_opens_the_disk_image() {
    for step in ["attach", "copy", "signature", "plist"] {
        for missing in [false, true] {
            let desk = Desk::new();
            if missing {
                desk.state().missing = step;
            } else {
                desk.state().fails = step;
            }
            let mut engine = desk.engine(Channel::MacApp);
            engine.install();
            let why = format!("{step}, missing: {missing}");
            desk.assert_fell_back(&engine, &why);
            assert_eq!(desk.apps(), ["Device Center.app"], "{why}");
        }
    }
}

#[test]
fn a_swap_that_fails_leaves_the_app_and_opens_the_disk_image() {
    let desk = Desk::new();
    desk.state().lose_copy = true;
    let mut engine = desk.engine(Channel::MacApp);
    engine.install();
    desk.assert_fell_back(&engine, "swap");
    assert_eq!(desk.apps(), ["Device Center.app"]);
}

#[test]
fn an_image_in_use_is_detached_by_force() {
    let desk = Desk::new();
    desk.state().fails = "detach";
    let mut engine = desk.engine(Channel::MacApp);
    engine.install();
    desk.assert_installed(&engine);
}

#[test]
fn an_image_that_stays_mounted_is_not_deleted_and_the_next_click_clears_it() {
    let desk = Desk::new();
    desk.state().fails = "detach both";
    let mut engine = desk.engine(Channel::MacApp);
    engine.install();
    desk.assert_fell_back(&engine, "detach");
    let mounted = desk.staging().join("image/Device Center.app");
    assert_eq!(program(&mounted), "program 0.1.21", "still mounted");

    desk.state().fails = "";
    let mut engine = desk.engine(Channel::MacApp);
    engine.install();
    desk.assert_installed(&engine);
}

#[test]
fn what_a_crashed_run_left_is_removed_first() {
    let desk = Desk::new();
    write_app(&desk.staging().join("Device Center.app"), "x", "9.9.9");
    write_app(
        &desk.staging().join("image/Device Center.app"),
        "x",
        "9.9.9",
    );
    let mut engine = desk.engine(Channel::MacApp);
    engine.install();
    desk.assert_installed(&engine);
}

#[test]
fn links_in_the_place_of_the_staging_folder_are_not_followed() {
    for inside in ["", "image", "Device Center.app"] {
        let desk = Desk::new();
        let other = tempfile::tempdir().unwrap();
        fs::write(other.path().join("keep"), "mine").unwrap();
        let link = desk.staging().join(inside);
        let link = PathBuf::from(link.to_str().unwrap().trim_end_matches('/'));
        fs::create_dir_all(link.parent().unwrap()).unwrap();
        std::os::unix::fs::symlink(other.path(), &link).unwrap();
        let mut engine = desk.engine(Channel::MacApp);
        engine.install();
        desk.assert_installed(&engine);
        assert_eq!(
            fs::read_to_string(other.path().join("keep")).unwrap(),
            "mine",
            "{inside:?}"
        );
    }
}

#[test]
fn an_image_with_another_app_another_version_or_none_is_not_installed() {
    for image in [
        Some((ID, "0.1.19")),
        Some((ID, "0.1.22")),
        Some((ID, "0.1.21 beta")),
        Some(("com.example.other", "0.1.21")),
        Some(("me.devanshchoubey.device-center.dcx", "0.1.21")),
        None,
    ] {
        let desk = Desk::new();
        desk.state().image = image.map(|(id, version)| (id.to_owned(), version.to_owned()));
        let mut engine = desk.engine(Channel::MacApp);
        engine.install();
        desk.assert_fell_back(&engine, &format!("{image:?}"));
        assert_eq!(desk.apps(), ["Device Center.app"]);
    }
}

#[test]
fn an_app_the_user_replaced_meanwhile_is_not_overwritten() {
    let desk = Desk::new();
    fs::write(desk.app.join(PLIST), format!("{ID}\n0.1.25")).unwrap();
    let mut engine = desk.engine(Channel::MacApp);
    engine.install();
    desk.assert_fell_back(&engine, "a newer one was dragged there by hand");
}

#[test]
fn a_disk_image_changed_after_the_download_is_not_even_attached() {
    let desk = Desk::new();
    let mut engine = desk.engine(Channel::MacApp);
    fs::write(desk.world.dir.path().join("updates").join(DMG), "swapped").unwrap();
    engine.install();
    assert_eq!(engine.status().phase, Phase::Available(v("0.1.21")));
    assert_eq!(engine.status().problem, Some(Problem::Verify));
    assert_eq!(program(&desk.app), "program 0.1.20");
    let state = desk.state();
    assert!(state.ran.is_empty() && state.started.is_empty());
}

#[test]
fn an_app_that_cannot_be_replaced_only_opens_the_disk_image() {
    let desk = Desk::new();
    let mut engine = desk.engine(Channel::MacDrag);
    engine.install();
    desk.assert_fell_back(&engine, "drag");
    assert_eq!(desk.state().ran.len(), 1, "only the mark");
}

/// With the Mac's own programs.
#[cfg(target_os = "macos")]
mod real {
    use std::process::Command;

    use super::*;

    /// The real programs, but the fallback opens no window on the machine running the tests.
    #[derive(Clone, Default)]
    struct Real(Arc<Mutex<Vec<String>>>);

    impl Launcher for Real {
        fn output(&self, program: &str, args: &[&OsStr]) -> io::Result<Output> {
            let out = dc_update::Programs.output(program, args);
            let line = format!("{:?} -> {out:?}", words(program, args));
            self.0.lock().unwrap().push(line);
            out
        }

        fn start(&self, program: &Path, args: &[&OsStr]) -> io::Result<()> {
            let line = format!("start {:?}", words(&program.to_string_lossy(), args));
            self.0.lock().unwrap().push(line);
            Ok(())
        }
    }

    fn run(program: &str, args: &[&OsStr]) {
        let out = Command::new(program).args(args).output().unwrap();
        assert!(out.status.success(), "{program} {args:?}: {out:?}");
    }

    fn real_app(app: &Path, version: &str) {
        write_app(app, ID, version);
        let plist = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{ID}</string>
<key>CFBundleExecutable</key><string>device-center</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
</dict></plist>
"#
        );
        fs::write(app.join(PLIST), plist).unwrap();
    }

    /// A disk image with 0.1.21, signed ad hoc, made in `work`.
    fn real_image(work: &Path) -> PathBuf {
        // The new program is this test's own: a real, native one that says something known.
        let source = work.join("image");
        let new = source.join("Device Center.app");
        real_app(&new, "0.1.21");
        fs::copy(std::env::current_exe().unwrap(), new.join(EXE)).unwrap();
        let sign = ["--force", "--sign", "-", "--timestamp=none"].map(OsStr::new);
        for part in [new.join(EXE), new.clone()] {
            run(
                "/usr/bin/codesign",
                &[&sign[..], &[part.as_os_str()]].concat(),
            );
        }
        let dmg = work.join("new.dmg");
        let create = ["create", "-ov", "-format", "UDZO", "-volname", "New"].map(OsStr::new);
        let from = [
            OsStr::new("-srcfolder"),
            source.as_os_str(),
            dmg.as_os_str(),
        ];
        // As packaging/macos/package.sh: a hosted Mac is sometimes busy with the image at first.
        let made = (0..4).any(|n| {
            std::thread::sleep(Duration::from_secs(5 * n));
            Command::new("/usr/bin/hdiutil")
                .args(create)
                .args(from)
                .status()
                .unwrap()
                .success()
        });
        assert!(made, "hdiutil create");
        dmg
    }

    /// The whole way: a small app signed ad hoc in a real disk image is installed over an old
    /// one, and the new program runs. Expected values: made here.
    #[test]
    fn the_real_programs_swap_a_real_app() {
        let work = tempfile::tempdir().unwrap();
        let work = fs::canonicalize(work.path()).unwrap();
        let app = work.join("apps/My Device Center.app");
        real_app(&app, "0.1.20");
        let dmg = real_image(&work);
        let world = World::new();
        world.net.serve("dmg", fs::read(&dmg).unwrap());
        let real = Real::default();
        let arch = std::env::consts::ARCH;
        let mut engine = engine_of(&world, Channel::MacApp, &app, arch, Box::new(real.clone()));
        engine.install();
        let log = real.0.lock().unwrap().join("\n");
        assert_eq!(
            engine.status().phase,
            Phase::Installed(v("0.1.21")),
            "{log}"
        );
        assert_eq!(
            engine.status().restart,
            Some(Restart::Relaunch(app.join(EXE)))
        );
        let left: Vec<_> = fs::read_dir(work.join("apps"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(left, ["My Device Center.app"], "{log}");
        run(
            "/usr/bin/codesign",
            &[
                OsStr::new("--verify"),
                OsStr::new("--strict"),
                app.as_os_str(),
            ],
        );
        let ran = Command::new(app.join(EXE)).arg("--list").output().unwrap();
        assert!(ran.status.success(), "{ran:?}");
        let said = String::from_utf8_lossy(&ran.stdout);
        assert!(said.contains("the_real_programs_swap_a_real_app"), "{said}");
    }
}
