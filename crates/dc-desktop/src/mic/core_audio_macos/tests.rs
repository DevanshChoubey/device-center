//! The macOS microphone logic over a fake Core Audio: nothing of this machine is read or changed.

use std::sync::{Arc, Mutex, PoisonError};

use super::*;

/// A made-up address (locally administered), written as Core Audio writes a Bluetooth input's
/// unique id.
const HEADSET_UID: &str = "02-00-00-00-00-01:input";
const HEADSET: u32 = 10;
const BUILT_IN: u32 = 20;

#[derive(Debug)]
struct State {
    devices: Vec<InputDevice>,
    default: u32,
    /// Every default input set, in order.
    set_defaults: Vec<u32>,
}

#[derive(Debug, Clone)]
struct Fake(Arc<Mutex<State>>);

impl Fake {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl CoreAudio for Fake {
    fn input_devices(&self) -> Result<Vec<InputDevice>, AudioError> {
        Ok(self.state().devices.clone())
    }
    fn default_input(&self) -> Result<u32, AudioError> {
        Ok(self.state().default)
    }
    fn set_default_input(&self, id: u32) -> Result<(), AudioError> {
        let mut state = self.state();
        state.default = id;
        state.set_defaults.push(id);
        Ok(())
    }
    fn set_mute(&self, id: u32, mute: bool) -> Result<(), AudioError> {
        for d in &mut self.state().devices {
            if d.id == id {
                d.muted = Some(mute);
            }
        }
        Ok(())
    }
}

fn headset(running: Option<bool>) -> InputDevice {
    InputDevice {
        id: HEADSET,
        uid: HEADSET_UID.to_owned(),
        transport: Transport::Bluetooth,
        muted: Some(false),
        running,
    }
}

fn built_in() -> InputDevice {
    InputDevice {
        id: BUILT_IN,
        uid: "BuiltInMicrophoneDevice".to_owned(),
        transport: Transport::BuiltIn,
        muted: Some(false),
        running: Some(false),
    }
}

/// The headset is the default input, as macOS makes it when it connects.
fn mac(running: Option<bool>) -> (MacMicrophones, Fake) {
    let fake = Fake(Arc::new(Mutex::new(State {
        devices: vec![headset(running), built_in()],
        default: HEADSET,
        set_defaults: Vec::new(),
    })));
    let ids = DeviceIds::new(|a| DeviceId::from_bytes([a[5]; 16]));
    (
        MacMicrophones::with_audio(ids, Box::new(fake.clone())),
        fake,
    )
}

fn headset_id() -> DeviceId {
    DeviceId::from_bytes([1; 16])
}

#[test]
fn a_headset_whose_use_cannot_be_read_is_left_out_never_music() {
    let (mut mac, _) = mac(None);
    let reading = mac.read().unwrap();
    assert_eq!(reading.headsets.get(&headset_id()), None);
}

#[test]
fn a_headset_an_app_records_from_is_call_quality() {
    let (mut mac, _) = mac(Some(true));
    let reading = mac.read().unwrap();
    assert_eq!(
        reading.headsets.get(&headset_id()),
        Some(&Headset {
            muted: false,
            quality: Quality::Call
        })
    );
    let (mut mac, _) = mac_idle();
    assert_eq!(
        mac.read()
            .unwrap()
            .headsets
            .get(&headset_id())
            .map(|h| h.quality),
        Some(Quality::Music)
    );
}

fn mac_idle() -> (MacMicrophones, Fake) {
    mac(Some(false))
}

#[test]
fn reading_never_changes_the_default_input_unless_keep_was_turned_on() {
    let (mut mac, fake) = mac_idle();
    let reading = mac.read().unwrap();
    assert_eq!(reading.keep, Keep::Off);
    assert_eq!(fake.state().set_defaults, Vec::<u32>::new());
}

#[test]
fn keep_off_puts_back_the_input_it_replaced() {
    let (mut mac, fake) = mac_idle();
    assert_eq!(mac.set_keep(true).unwrap().keep, Keep::On);
    assert_eq!(fake.state().default, BUILT_IN);
    assert_eq!(mac.set_keep(false).unwrap().keep, Keep::Off);
    assert_eq!(fake.state().default, HEADSET);
}

// Coordinator review of #166: turning it on while on recorded the built-in microphone as the
// input to put back.
#[test]
fn keep_turned_on_twice_still_puts_back_the_first_input() {
    let (mut mac, fake) = mac_idle();
    mac.set_keep(true).unwrap();
    assert_eq!(mac.set_keep(true).unwrap().keep, Keep::On);
    assert_eq!(fake.state().default, BUILT_IN);
    mac.set_keep(false).unwrap();
    assert_eq!(fake.state().default, HEADSET);
}

#[test]
fn keep_off_leaves_the_default_when_the_replaced_input_is_gone() {
    let (mut mac, fake) = mac_idle();
    mac.set_keep(true).unwrap();
    fake.state().devices.retain(|d| d.id != HEADSET);
    assert_eq!(mac.set_keep(false).unwrap().keep, Keep::Off);
    assert_eq!(fake.state().default, BUILT_IN);
}

#[test]
fn while_kept_a_headset_made_default_again_is_replaced() {
    let (mut mac, fake) = mac_idle();
    mac.set_keep(true).unwrap();
    // macOS makes the reconnected headset the default input.
    fake.state().default = HEADSET;
    assert_eq!(mac.read().unwrap().keep, Keep::On);
    assert_eq!(fake.state().default, BUILT_IN);
    // And off still puts back the first one.
    mac.set_keep(false).unwrap();
    assert_eq!(fake.state().default, HEADSET);
}

#[test]
fn keep_with_no_other_microphone_is_refused_and_changes_nothing() {
    let (mut mac, fake) = mac_idle();
    fake.state().devices.retain(|d| d.id == HEADSET);
    assert!(matches!(mac.set_keep(true), Err(DesktopError::Refused(_))));
    assert_eq!(fake.state().set_defaults, Vec::<u32>::new());
}

#[test]
fn mute_is_set_and_read_back() {
    let (mut mac, _) = mac_idle();
    let reading = mac.set_mute(headset_id(), true).unwrap();
    assert_eq!(
        reading.headsets.get(&headset_id()).map(|h| h.muted),
        Some(true)
    );
}

// Keep music quality through what really happens (2026-12-24): restarts, reconnects, a choice by hand.

fn usb() -> InputDevice {
    InputDevice {
        id: 30,
        uid: "AppleUSBAudioEngine:test".to_owned(),
        transport: Transport::Other,
        muted: Some(false),
        running: Some(false),
    }
}

/// The app started again: a new backend over the same Mac and file.
fn again(fake: &Fake, file: &std::path::Path) -> MacMicrophones {
    let ids = DeviceIds::new(|a| DeviceId::from_bytes([a[5]; 16]));
    MacMicrophones::with_audio(ids, Box::new(fake.clone())).kept_in(file.to_owned())
}

/// The headset went away and came back: Core Audio gives it a new id, and macOS makes it the
/// default input.
fn reconnect(fake: &Fake, id: u32) {
    let mut state = fake.state();
    for d in &mut state.devices {
        if d.transport == Transport::Bluetooth {
            d.id = id;
        }
    }
    state.default = id;
}

#[test]
fn it_is_still_on_after_the_app_or_the_mac_starts_again() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("device-center/kept.json");
    let (_, fake) = mac_idle();
    again(&fake, &file).set_keep(true).unwrap();
    reconnect(&fake, 11);
    let mut mac = again(&fake, &file);
    assert_eq!(mac.read().unwrap().keep, Keep::On);
    assert_eq!(fake.state().default, BUILT_IN);
    // And off puts the headset back, though its Core Audio id is another one now.
    assert_eq!(mac.set_keep(false).unwrap().keep, Keep::Off);
    assert_eq!(fake.state().default, 11);
    assert!(!file.exists());
}

#[test]
fn the_file_holds_no_bluetooth_address() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("kept.json");
    let (_, fake) = mac_idle();
    again(&fake, &file).set_keep(true).unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("02-00-00"), "{text}");
    assert!(text.contains(&headset_id().to_string()));
}

#[test]
fn a_file_that_cannot_be_read_is_off_and_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("kept.json");
    let (_, fake) = mac_idle();
    for text in ["", "{}", "[1", r#"{"before":{"headset":"zz"},"set":null}"#] {
        std::fs::write(&file, text).unwrap();
        assert_eq!(again(&fake, &file).read().unwrap().keep, Keep::Off);
    }
    assert_eq!(fake.state().set_defaults, Vec::<u32>::new());
}

#[test]
fn a_reconnected_headset_is_put_back_by_off() {
    let (mut mac, fake) = mac_idle();
    mac.set_keep(true).unwrap();
    reconnect(&fake, 11);
    assert_eq!(mac.read().unwrap().keep, Keep::On);
    mac.set_keep(false).unwrap();
    assert_eq!(fake.state().default, 11);
}

#[test]
fn a_headset_microphone_chosen_by_hand_stays_chosen() {
    let (mut mac, fake) = mac_idle();
    mac.set_keep(true).unwrap();
    mac.connecting = Duration::ZERO;
    // The person picks the headset in System Settings; it was connected all along.
    fake.state().default = HEADSET;
    assert_eq!(mac.read().unwrap().keep, Keep::Off);
    assert_eq!(fake.state().default, HEADSET);
    assert_eq!(mac.read().unwrap().keep, Keep::Off, "and it stays off");
}

#[test]
fn another_microphone_chosen_by_hand_is_not_replaced() {
    let (mut mac, fake) = mac_idle();
    fake.state().devices.push(usb());
    // Chosen before: no reason to change it to the built-in one.
    fake.state().default = 30;
    assert_eq!(mac.set_keep(true).unwrap().keep, Keep::On);
    assert_eq!(fake.state().default, 30);
    mac.set_keep(false).unwrap();
    assert_eq!(fake.state().default, 30);
    // A headset that connects does not cost the person their choice.
    mac.set_keep(true).unwrap();
    reconnect(&fake, 11);
    assert_eq!(mac.read().unwrap().keep, Keep::On);
    assert_eq!(fake.state().default, 30);
    mac.set_keep(false).unwrap();
    reconnect(&fake, HEADSET);
    // Chosen while it is on: off leaves it.
    fake.state().default = HEADSET;
    mac.set_keep(true).unwrap();
    fake.state().default = 30;
    assert_eq!(mac.read().unwrap().keep, Keep::On);
    mac.set_keep(false).unwrap();
    assert_eq!(fake.state().default, 30);
}

#[test]
fn a_second_headset_is_no_other_microphone() {
    let (mut mac, fake) = mac_idle();
    let mut second = headset(Some(false));
    second.id = 12;
    second.uid = "02-00-00-00-00-02:input".to_owned();
    fake.state().devices.push(second);
    mac.set_keep(true).unwrap();
    // The second one connects and macOS picks it.
    fake.state().default = 12;
    assert_eq!(mac.read().unwrap().keep, Keep::On);
    assert_eq!(fake.state().default, BUILT_IN);
    fake.state().devices.retain(|d| d.id != BUILT_IN);
    fake.state().default = 12;
    assert_eq!(mac.read().unwrap().keep, Keep::NoOtherMic);
    assert_eq!(fake.state().default, 12);
}

#[test]
fn with_no_other_microphone_it_waits_and_holds_again_once_there_is_one() {
    let (mut mac, fake) = mac_idle();
    fake.state().devices = vec![headset(Some(false)), usb()];
    mac.set_keep(true).unwrap();
    fake.state().devices.retain(|d| d.id == HEADSET);
    fake.state().default = HEADSET;
    assert_eq!(mac.read().unwrap().keep, Keep::NoOtherMic);
    fake.state().devices.push(usb());
    assert_eq!(mac.read().unwrap().keep, Keep::On);
    assert_eq!(fake.state().default, 30);
}

#[test]
fn dcx_reads_and_never_changes_the_default_input() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("kept.json");
    let (_, fake) = mac_idle();
    again(&fake, &file).set_keep(true).unwrap();
    reconnect(&fake, 11);
    let set = fake.state().set_defaults.len();
    assert_eq!(
        again(&fake, &file).holds(false).read().unwrap().keep,
        Keep::Off
    );
    assert_eq!(fake.state().set_defaults.len(), set);
    assert!(file.exists(), "the app holds it");
}
