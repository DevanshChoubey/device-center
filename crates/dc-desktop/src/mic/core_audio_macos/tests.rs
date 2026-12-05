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
