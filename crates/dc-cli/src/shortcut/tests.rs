use std::sync::atomic::AtomicUsize;
use std::sync::{Arc, Mutex};

use dc_api::desktop::mic::{Headset, Keep, MicReading, Quality};
use dc_api::desktop::output::Output;
use dc_api::frames::RecordedFrom;
use dc_api::testing::{self, ReplayOptions};
use dc_api::{DeviceManager, ManagerConfig};
use dc_core::Clock;

use super::*;
use crate::app::{Devices, Wake};

// derived-upstream: BudsLink sonySocketV1.js, commit c7d169b (header of the fixture): a
// WH-1000XM4 named "Studio Cans", noise cancelling confirmed.
const INIT: &str = include_str!("../../../dc-api/tests/fixtures/xm4_init_derived.txt");

/// A `dcx` run on the recorded headphones, with its own manager (no app runs).
fn app() -> App {
    let wake = Arc::new(Wake::default());
    let repaint_wake = Arc::clone(&wake);
    let transport = testing::recorded(INIT, ReplayOptions::default()).unwrap();
    let manager = DeviceManager::start(
        transport,
        Clock::system(),
        Arc::new(move || repaint_wake.notify()),
        ManagerConfig::new([0; 32]),
    )
    .unwrap();
    manager.listed().wait().unwrap();
    App {
        manager: Devices::Own(manager),
        wake,
        clock: Clock::system(),
        frames: None,
        dropped: Arc::new(AtomicUsize::new(0)),
        recorded_from: RecordedFrom::Replay,
    }
}

fn cans(app: &App) -> DeviceId {
    app.devices()
        .iter()
        .find(|d| d.name.as_deref() == Some("Studio Cans"))
        .unwrap()
        .id
}

struct Plays(Output);

impl Outputs for Plays {
    fn read(&mut self) -> Result<Output, DesktopError> {
        Ok(self.0)
    }
}

/// The sound system's microphones: what it reads, what a change reads back, and the changes asked.
struct FakeMics {
    reading: MicReading,
    /// `None`: a change does not read back.
    after: Option<MicReading>,
    asked: Arc<Mutex<Vec<(DeviceId, bool)>>>,
}

impl Microphones for FakeMics {
    fn read(&mut self) -> Result<MicReading, DesktopError> {
        Ok(self.reading.clone())
    }

    fn set_mute(&mut self, device: DeviceId, mute: bool) -> Result<MicReading, DesktopError> {
        self.asked.lock().unwrap().push((device, mute));
        self.after
            .clone()
            .ok_or_else(|| DesktopError::Refused("the mute did not read back".to_owned()))
    }

    fn set_keep(&mut self, _keep: bool) -> Result<MicReading, DesktopError> {
        Err(DesktopError::NotOnThisSystem)
    }
}

fn reading(device: DeviceId, muted: bool) -> MicReading {
    MicReading {
        headsets: [(
            device,
            Headset {
                muted,
                quality: Quality::Music,
            },
        )]
        .into(),
        keep: Keep::Off,
        other_mic: false,
    }
}

fn sound(output: Output, mics: Option<FakeMics>) -> Sound {
    Sound {
        outputs: Some(Box::new(Plays(output))),
        mics: mics.map(|m| Box::new(m) as Box<dyn Microphones>),
    }
}

fn failed(result: Result<Vec<String>, Failure>) -> (u8, String) {
    match result {
        Ok(lines) => panic!("not a failure: {lines:?}"),
        Err(f) => (f.code, f.message),
    }
}

// The wording is ours, matching the app's notifications in meaning (derived-doc:
// design/mock/index.html `TOASTS` and design/mock/NOTES.md G122, approved by the coordinator
// 2026-12-06); the exit codes are those of main.rs (1 nothing changed, 3 not confirmed).

#[test]
fn mute_counts_once_the_sound_system_reads_it_back() {
    let app = app();
    let id = cans(&app);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mics = FakeMics {
        reading: reading(id, false),
        after: Some(reading(id, true)),
        asked: Arc::clone(&asked),
    };
    let lines = press(
        &app,
        Action::Mute,
        &mut sound(Output::Bluetooth(id), Some(mics)),
    )
    .unwrap();
    assert_eq!(*asked.lock().unwrap(), [(id, true)]);
    assert_eq!(
        lines,
        ["Studio Cans: microphone muted. Confirmed by the sound system."]
    );
    app.stop();
}

#[test]
fn a_mute_that_does_not_read_back_is_not_confirmed() {
    let app = app();
    let id = cans(&app);
    let mics = FakeMics {
        reading: reading(id, true),
        after: None,
        asked: Arc::default(),
    };
    let result = press(
        &app,
        Action::Mute,
        &mut sound(Output::Bluetooth(id), Some(mics)),
    );
    assert_eq!(
        failed(result),
        (
            3,
            "The sound system did not confirm the change. The microphone of Studio Cans is still \
             muted."
                .to_owned()
        )
    );
    app.stop();
}

#[test]
fn a_microphone_the_sound_system_does_not_list_is_not_changed() {
    let app = app();
    let id = cans(&app);
    let other = DeviceId::from_bytes([9; 16]);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mics = FakeMics {
        reading: reading(other, false),
        after: None,
        asked: Arc::clone(&asked),
    };
    let result = press(
        &app,
        Action::Mute,
        &mut sound(Output::Bluetooth(id), Some(mics)),
    );
    assert_eq!(
        failed(result),
        (
            1,
            "Studio Cans: microphone not changed. The sound system does not list its microphone, \
             or did not answer. Nothing changed."
                .to_owned()
        )
    );
    assert!(asked.lock().unwrap().is_empty());
    app.stop();
}

#[test]
fn sound_that_goes_elsewhere_changes_nothing() {
    let app = app();
    let id = cans(&app);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mics = FakeMics {
        reading: reading(id, false),
        after: Some(reading(id, true)),
        asked: Arc::clone(&asked),
    };
    let result = press(
        &app,
        Action::Mute,
        &mut sound(Output::NotBluetooth, Some(mics)),
    );
    assert_eq!(
        failed(result),
        (
            1,
            "Not sure which headphones: sound does not play to headphones Device Center knows. \
             Nothing changed."
                .to_owned()
        )
    );
    assert!(asked.lock().unwrap().is_empty());
    app.stop();
}

#[test]
fn next_mode_the_headphones_do_not_confirm_is_not_confirmed() {
    let app = app();
    let id = cans(&app);
    // The recording answers no write and then ends, so the link drops: the last confirmed mode is
    // stale, not current (rule A2), and is not named.
    let result = press(
        &app,
        Action::NextMode,
        &mut sound(Output::Bluetooth(id), None),
    );
    assert_eq!(
        failed(result),
        (
            3,
            "Studio Cans did not confirm the change. Its listening mode is not known now."
                .to_owned()
        )
    );
    app.stop();
}

#[test]
fn a_mode_not_confirmed_names_the_confirmed_one_while_it_is_current() {
    let app = app();
    let s = app.device(cans(&app)).unwrap();
    let failure = mode_failed(&s, Some(ListeningMode::NoiseCancelling));
    assert_eq!(
        (failure.code, failure.message.as_str()),
        (
            3,
            "Studio Cans did not confirm the change. Still on Noise Cancelling."
        )
    );
    app.stop();
}

#[test]
fn connect_disconnects_the_headphones_sound_plays_to_once_the_system_reports_it() {
    let app = app();
    let id = cans(&app);
    let lines = press(
        &app,
        Action::Connect,
        &mut sound(Output::Bluetooth(id), None),
    )
    .unwrap();
    assert_eq!(
        lines,
        ["Studio Cans disconnected. Confirmed by the system."]
    );
    app.stop();
}

#[test]
fn without_the_app_connect_has_no_headphones_to_connect() {
    let app = app();
    let result = press(&app, Action::Connect, &mut Sound::none());
    assert_eq!(
        failed(result),
        (
            1,
            "No headphones to connect. Connect your headphones once in Device Center, and this \
             command connects them next time while Device Center is running. Nothing changed."
                .to_owned()
        )
    );
    app.stop();
}

#[test]
fn a_confirmed_mode_is_named_as_the_headphones_report_it() {
    let app = app();
    let s = app.device(cans(&app)).unwrap();
    assert_eq!(
        mode_outcome(&s, Ok(WriteOutcome::Confirmed), Some(ListeningMode::Wind)).unwrap(),
        ["Studio Cans: Wind Noise Reduction. Confirmed by the headphones."]
    );
    // Confirmed, but the headphones no longer report a current mode: not shown as confirmed.
    let (code, message) = failed(mode_outcome(&s, Ok(WriteOutcome::Confirmed), None));
    assert_eq!(
        (code, message.as_str()),
        (
            3,
            "Studio Cans did not confirm the change. Its listening mode is not known now."
        )
    );
    app.stop();
}
