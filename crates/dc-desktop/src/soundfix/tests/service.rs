//! What the app is answered, over the engine tests' fake sound system and a temporary store.
//! The addresses are made up (rule E8); ids are the address repeated, so no key is needed.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use dc_core::DeviceId;

use super::super::Store;
use super::super::service::{Ask, Chosen, Failure, Running, SoundFix, What};
use super::super::{ProfileError, SoundFixError};
use super::engine::{Fake, World, world};
use crate::DesktopError;
use crate::mic::DeviceIds;

fn id(last: u8) -> DeviceId {
    DeviceId::from_bytes([last; 16])
}

// provenance: made up for this test; a preamp of -10 dB above the single +3 dB peak, so the
// level lowered is the file's.
const PROFILE: &str = "Preamp: -10 dB\nFilter 1: ON PK Fc 8000 Hz Gain 3 dB Q 2\n";

struct Rig {
    world: Arc<Mutex<World>>,
    fix: SoundFix,
    dir: tempfile::TempDir,
}

fn rig_with(picked: Result<Option<PathBuf>, DesktopError>) -> Rig {
    let world = world();
    let dir = tempfile::tempdir().unwrap();
    let fix = SoundFix::new(
        Box::new(Fake(Arc::clone(&world))),
        Store::new(dir.path().join("store")),
        DeviceIds::new(|a| id(a[5])),
        Arc::new(move || picked.clone()),
    );
    Rig { world, fix, dir }
}

fn rig() -> Rig {
    rig_with(Ok(None))
}

fn file(dir: &Path, name: &str, text: &str) -> PathBuf {
    let path = dir.join(name);
    std::fs::write(&path, text).unwrap();
    path
}

fn ask(device: u8, what: What) -> Ask {
    Ask {
        device: id(device),
        request: Some(7),
        what,
    }
}

impl Rig {
    fn import(&mut self, device: u8) -> super::super::service::Answer {
        let f = file(self.dir.path(), "Made Up ParametricEQ.txt", PROFILE);
        self.fix.answer(&ask(device, What::Picked(Ok(Some(f)))))
    }

    fn running(&mut self, device: u8) -> Running {
        self.fix
            .answer(&ask(device, What::Read))
            .reading
            .unwrap()
            .running
    }
}

#[test]
fn importing_a_file_makes_it_that_devices_profile() {
    let mut r = rig();
    let made_up = Chosen {
        name: "Made Up".to_owned(),
        filters: 1,
    };
    let answer = r.import(1);
    assert_eq!(answer.imported, Some(made_up.clone()));
    assert_eq!(answer.failure, None);
    let reading = answer.reading.unwrap();
    assert_eq!(reading.chosen, Some(made_up));
    assert!(reading.connected && reading.smart_filters);
    assert_eq!(reading.running, Running::Off);
    // Another pair has chosen nothing.
    let other = r.fix.answer(&ask(2, What::Read)).reading.unwrap();
    assert_eq!(other.chosen, None);
    assert!(!other.connected);
    assert_eq!(other.profiles, ["Made Up"]);
}

#[test]
fn a_refused_file_says_why_and_changes_nothing() {
    let mut r = rig();
    let f = file(r.dir.path(), "g.txt", "GraphicEQ: 20 0.0; 30 1.0\n");
    let answer = r.fix.answer(&ask(1, What::Picked(Ok(Some(f)))));
    assert_eq!(
        answer.failure,
        Some(Failure::Import(SoundFixError::Profile(
            ProfileError::GraphicEq
        )))
    );
    assert_eq!(answer.reading.unwrap().chosen, None);
}

#[test]
fn on_and_off_are_read_back_for_this_pair_and_named_elsewhere() {
    let mut r = rig();
    r.import(1);
    r.world
        .lock()
        .unwrap()
        .headphones
        .push((51, 2, "Other Buds"));
    let on = r.fix.answer(&ask(1, What::Set(true)));
    assert_eq!(on.failure, None);
    assert_eq!(on.request, Some(7));
    assert_eq!(on.reading.unwrap().running, Running::On { preamp: -10_000 });
    assert_eq!(
        r.running(2),
        Running::Elsewhere(Some("Test Buds".to_owned()))
    );
    r.world.lock().unwrap().headphones.remove(0);
    assert_eq!(r.running(1), Running::Waiting);
    assert_eq!(r.running(2), Running::Elsewhere(None));
    let off = r.fix.answer(&ask(1, What::Set(false)));
    assert_eq!(off.failure, None);
    assert_eq!(off.reading.unwrap().running, Running::Off);
}

#[test]
fn a_filter_that_ended_is_still_named_until_it_is_turned_on_again() {
    let mut r = rig();
    r.import(1);
    r.fix.answer(&ask(1, What::Set(true)));
    r.world.lock().unwrap().alive = false;
    assert_eq!(r.running(1), Running::Stopped);
    assert_eq!(r.running(1), Running::Stopped);
    r.fix.answer(&ask(1, What::Set(true)));
    assert_eq!(r.running(1), Running::On { preamp: -10_000 });
}

#[test]
fn what_could_not_happen_is_told_apart() {
    let mut r = rig();
    let none = r.fix.answer(&ask(1, What::Set(true)));
    assert_eq!(
        none.failure,
        Some(Failure::TurnOn(SoundFixError::NoProfile))
    );
    r.import(1);
    r.world.lock().unwrap().links = false;
    let not = r.fix.answer(&ask(1, What::Set(true)));
    assert_eq!(not.failure, Some(Failure::NotConfirmed));
    assert_eq!(not.reading.unwrap().running, Running::Off);
    r.world.lock().unwrap().unreachable = true;
    let reading = r.fix.answer(&ask(1, What::Read)).reading.unwrap();
    assert!(!reading.smart_filters);
}

#[test]
fn the_chooser_runs_off_the_thread_and_its_file_is_imported() {
    let dir = tempfile::tempdir().unwrap();
    let f = file(dir.path(), "Made Up ParametricEQ.txt", PROFILE);
    let r = rig_with(Ok(Some(f)));
    let (tx, rx) = mpsc::channel();
    let tx = Mutex::new(tx);
    let asks = r
        .fix
        .spawn(Arc::new(move |a| tx.lock().unwrap().send(a).unwrap()))
        .unwrap();
    asks.send(ask(1, What::Choose)).unwrap();
    let answer = rx.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(answer.imported.map(|c| c.name), Some("Made Up".to_owned()));
}

#[test]
fn turning_on_one_that_is_not_running_replaces_it() {
    let mut r = rig();
    r.import(1);
    r.fix.answer(&ask(1, What::Set(true)));
    r.world.lock().unwrap().links = false;
    assert_eq!(r.running(1), Running::NotRunning);
    // The old one is taken away and a new one tried, which here is not linked either; it is
    // never answered "already on".
    let again = r.fix.answer(&ask(1, What::Set(true)));
    assert_eq!(again.failure, Some(Failure::NotConfirmed));
    assert_eq!(again.reading.unwrap().running, Running::Off);
}

#[test]
fn no_chooser_is_said() {
    let mut r = rig();
    let answer = r
        .fix
        .answer(&ask(1, What::Picked(Err(DesktopError::NoService))));
    assert_eq!(answer.failure, Some(Failure::NoChooser));
}
