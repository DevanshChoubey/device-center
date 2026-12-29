//! Trials, on a keyboard made up here: what the service saves, sends, asks and puts back.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use dc_core::{Clock, Timestamp};
use dc_protocol::input::Frame;
use dc_transport::input::{HidError, InputBus, InputLink, Interface};

use super::*;
use tests_razer::Mouse;

const OLD: [u8; 7] = [2, 2, 3, 8, 0xFF, 0x95, 0];

#[derive(Default)]
struct Inside {
    light: Vec<u8>,
    firmware: u8,
    deaf: bool,
    /// Pulled out as soon as it was changed.
    fails: bool,
    unplugged: bool,
    changes: Vec<Vec<u8>>,
    /// Whether the file with the old value was there when the change came.
    kept: Vec<bool>,
    dir: std::path::PathBuf,
}

#[derive(Clone, Default)]
struct Keyboard(Arc<Mutex<Inside>>);

impl Keyboard {
    fn with<T>(&self, f: impl FnOnce(&mut Inside) -> T) -> T {
        f(&mut self.0.lock().unwrap())
    }

    fn changes(&self) -> usize {
        self.with(|k| k.changes.len())
    }

    fn light(&self) -> Vec<u8> {
        self.with(|k| k.light.clone())
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let model = dc_protocol::input::find(0x3151, 0x5030).unwrap();
        let one = Interface {
            model,
            ids: (0x3151, 0x5030),
            name: None,
            identity: b"made-up".to_vec(),
            node: "made-up".to_owned(),
            layout: None,
        };
        Ok(self.with(|k| if k.unplugged { vec![] } else { vec![one] }))
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        if self.with(|k| k.unplugged) {
            return Err(HidError::Unplugged);
        }
        Ok(Box::new(Link(self.clone(), vec![0; 64])))
    }
}

struct Link(Keyboard, Vec<u8>);

impl InputLink for Link {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame.bytes();
        self.1 = self.0.with(|k| {
            if k.unplugged {
                return Err(HidError::Unplugged);
            }
            let mut answer = match bytes[0] {
                // Model 4211: its sources disagree.
                0x8F => vec![0x8F, 0x73, 0x10, 0, 0, 0, 0, k.firmware, 5],
                0x87 => [&[0x87], &k.light[..]].concat(),
                0x84 => vec![0x84, 1],
                0x89 => vec![0x89, 0, 0, 0, 0, 1],
                0x07 => {
                    let file = std::fs::read_to_string(k.dir.join("trials.json"));
                    k.kept
                        .push(file.is_ok_and(|t| t.contains("\"old\":[2,2,3,8,255,149,0]")));
                    k.changes.push(bytes.to_vec());
                    if !k.deaf {
                        k.light = bytes[1..8].to_vec();
                    }
                    k.unplugged = k.fails;
                    bytes.to_vec()
                }
                _ => bytes.to_vec(),
            };
            answer.resize(64, 0);
            Ok(answer)
        })?;
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.1.clone())
    }
}

struct Desk {
    running: Option<InputDevices>,
    keyboard: Keyboard,
    dir: tempfile::TempDir,
    id: DeviceId,
}

fn service(keyboard: &Keyboard, dir: &std::path::Path) -> InputDevices {
    talk::QUICK.set(true);
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(keyboard.clone());
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir);
    service.listed().wait().unwrap();
    service
}

impl Desk {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let keyboard = Keyboard::default();
        keyboard.with(|k| {
            k.light = OLD.to_vec();
            k.firmware = 1;
            k.dir = dir.path().to_owned();
        });
        let service = service(&keyboard, dir.path());
        let id = service.snapshots()[0].peripheral.id;
        service.read_settings(id).wait().unwrap();
        Self {
            running: Some(service),
            keyboard,
            dir,
            id,
        }
    }

    /// The program ends, well or in the middle, and starts again.
    fn again(&mut self) {
        // The first one ends before the next one starts.
        self.running = None;
        self.running = Some(service(&self.keyboard, self.dir.path()));
    }

    fn service(&self) -> &InputDevices {
        self.running.as_ref().unwrap()
    }

    fn start(&self, way: u8) -> Result<(), ApiError> {
        self.service()
            .try_it(self.id, Trial::LightColour, way)
            .wait()
    }

    fn stage(&self) -> TrialStage {
        self.service().trial().unwrap().stage
    }

    fn report(&self) -> String {
        self.service().trial().unwrap().report.unwrap()
    }

    fn file(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("trials.json")).unwrap()
    }

    fn takes_colours(&self) -> bool {
        let settings = self.service().snapshots().remove(0).settings.unwrap();
        settings.offers.iter().any(|o| o.takes(&red()))
    }

    fn is_untouched(&self) -> bool {
        self.keyboard.changes() == 0 && self.keyboard.light() == OLD
    }
}

fn red() -> InputSetting {
    let light = Light {
        effect: LightEffect::Static,
        colour: Some(Colour { r: 255, g: 0, b: 0 }),
        second: None,
        speed: None,
    };
    InputSetting::Light(LightZone::Keys, light)
}

#[test]
fn the_old_value_is_on_the_disk_before_the_change_and_goes_back_after_a_no() {
    let desk = Desk::new();
    assert_eq!(
        desk.service().trials(desk.id).can,
        [Trial::LightColour, Trial::LetGo, Trial::Top]
    );
    desk.start(7).unwrap();
    assert!(matches!(desk.stage(), TrialStage::Asking { .. }));
    assert_eq!(desk.keyboard.with(|k| k.kept.clone()), [true]);
    assert_eq!(desk.keyboard.light(), [1, 2, 3, 7, 0, 0, 255]);
    // Nothing else is changed meanwhile.
    let other = desk
        .service()
        .set(desk.id, InputSetting::Debounce(3))
        .wait();
    assert_eq!(other, Err(ApiError::WritePending));
    desk.service().answer_trial(false).wait().unwrap();
    assert_eq!(desk.stage(), TrialStage::Back(Because::No));
    assert_eq!(desk.keyboard.light(), OLD);
    assert!(desk.file().contains("\"running\":null"));
    assert!(!desk.takes_colours());
    let report = desk.report();
    for line in [
        "Product id: 3151:5030, model number 4211",
        "Firmware: 5.01",
        "Tried: one colour, number 7",
        "Before: 02 02 03 08 FF 95 00",
        "Sent: 07 01 02 03 07 00 00 FF EC",
        "Answered: 01 02 03 07 00 00 FF",
        "The person said: no, after 0 s",
        "Put back: yes, read again: 02 02 03 08 FF 95 00",
    ] {
        assert!(report.contains(line), "{line}\n{report}");
    }
    assert!(!report.contains(&desk.id.to_string()));
}

#[test]
fn only_a_yes_keeps_it_and_it_can_be_closed_again() {
    let mut desk = Desk::new();
    desk.start(8).unwrap();
    desk.service().answer_trial(true).wait().unwrap();
    assert_eq!(desk.stage(), TrialStage::Kept);
    assert_eq!(desk.keyboard.light(), [1, 2, 3, 8, 0, 0, 255]);
    assert!(desk.report().contains("The person said: yes"));
    assert!(desk.takes_colours());
    let outcome = desk.service().set(desk.id, red()).wait();
    assert_eq!(outcome, Ok(WriteOutcome::Confirmed));
    // Also after the next start, but not with another firmware.
    desk.again();
    desk.service().read_settings(desk.id).wait().unwrap();
    assert!(desk.takes_colours() && desk.service().trial().is_none());
    desk.keyboard.with(|k| k.firmware = 2);
    desk.service().read_settings(desk.id).wait().unwrap();
    assert!(!desk.takes_colours());
    desk.keyboard.with(|k| k.firmware = 1);
    desk.service().read_settings(desk.id).wait().unwrap();
    let opened = desk.service().trials(desk.id).opened.remove(0);
    let changes = desk.keyboard.changes();
    desk.service().close_opened(opened).wait().unwrap();
    assert!(!desk.takes_colours() && desk.keyboard.changes() == changes);
    let refused = desk.service().set(desk.id, red()).wait();
    assert!(refused.is_err() && desk.keyboard.changes() == changes);
}

#[test]
fn without_an_answer_the_old_value_goes_back_by_itself() {
    let desk = Desk::new();
    desk.service().shared.trials().limit = Duration::ZERO;
    desk.start(7).unwrap();
    // Any order comes after the end of the time.
    desk.service().read_settings(desk.id).wait().unwrap();
    assert_eq!(desk.stage(), TrialStage::Back(Because::Late));
    assert_eq!(desk.keyboard.light(), OLD);
    // A yes that comes too late keeps nothing.
    assert!(desk.service().answer_trial(true).wait().is_err());
    assert!(desk.report().contains("The person said: nothing"));
}

#[test]
fn closing_the_program_puts_the_old_value_back() {
    let mut desk = Desk::new();
    desk.start(7).unwrap();
    desk.again();
    assert_eq!(desk.keyboard.light(), OLD);
    assert_eq!(desk.service().trial(), None);
}

#[test]
fn a_change_that_is_not_taken_is_never_asked_about() {
    let desk = Desk::new();
    desk.keyboard.with(|k| k.deaf = true);
    desk.start(7).unwrap();
    assert_eq!(desk.stage(), TrialStage::Back(Because::NotTaken));
    assert_eq!(desk.keyboard.changes(), 1);
    assert!(desk.report().contains("The device did not take it."));
}

#[test]
fn after_a_pulled_cable_the_next_start_offers_the_old_value() {
    let mut desk = Desk::new();
    desk.keyboard.with(|k| k.fails = true);
    desk.start(7).unwrap();
    assert_eq!(desk.stage(), TrialStage::Stuck(StuckBy::Away));
    desk.again();
    assert_eq!(desk.stage(), TrialStage::Unfinished);
    assert!(desk.service().trial().unwrap().old.starts_with("breathing"));
    // Still away: it is not called back.
    desk.service().put_trial_back().wait().unwrap();
    assert_eq!(desk.stage(), TrialStage::Stuck(StuckBy::Away));
    assert_eq!(desk.keyboard.light(), [1, 2, 3, 7, 0, 0, 255]);
    desk.keyboard
        .with(|k| (k.unplugged, k.fails) = (false, false));
    desk.again();
    // No other trial before it is settled.
    assert!(desk.start(8).is_err());
    desk.service().put_trial_back().wait().unwrap();
    assert_eq!(desk.stage(), TrialStage::Back(Because::CutOff));
    assert_eq!(desk.keyboard.light(), OLD);
    desk.again();
    assert_eq!(desk.service().trial(), None);
}

#[test]
fn a_cut_off_trial_can_be_left_as_it_is() {
    let mut desk = Desk::new();
    desk.keyboard.with(|k| k.fails = true);
    desk.start(7).unwrap();
    desk.keyboard
        .with(|k| (k.unplugged, k.fails) = (false, false));
    desk.again();
    desk.service().leave_trial().wait().unwrap();
    assert_eq!(desk.service().trial(), None);
    assert_eq!(desk.keyboard.changes(), 1);
    desk.again();
    assert_eq!(desk.service().trial(), None);
}

#[test]
fn nothing_is_sent_when_the_old_value_is_not_known_or_cannot_be_kept() {
    // It says white in a way that cannot be sent back.
    let desk = Desk::new();
    let white = vec![1, 2, 3, 8, 255, 255, 255];
    desk.keyboard.with(|k| k.light.clone_from(&white));
    assert!(desk.start(7).is_err());
    assert_eq!((desk.keyboard.changes(), desk.keyboard.light()), (0, white));
    // The file cannot be read: it can hold the old value of another trial.
    let desk = Desk::new();
    let file = desk.dir.path().join("trials.json");
    std::fs::write(&file, "{").unwrap();
    assert!(desk.start(7).is_err() && desk.is_untouched());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "{");
    // It cannot be written: a folder is in its place.
    let desk = Desk::new();
    std::fs::create_dir(desk.dir.path().join("trials.json")).unwrap();
    assert!(desk.start(7).is_err() && desk.is_untouched());
    // A value nobody lists.
    let desk = Desk::new();
    assert!(desk.start(6).is_err() && desk.is_untouched());
}

#[test]
fn another_device_center_leaves_a_trial_alone_while_it_runs() {
    let desk = Desk::new();
    desk.start(7).unwrap();
    let other = service(&desk.keyboard, desk.dir.path());
    assert!(other.put_trial_back().wait().is_err());
    assert!(other.leave_trial().wait().is_err());
    assert!(other.try_it(desk.id, Trial::LightColour, 8).wait().is_err());
    let refusal = |error: ApiError| assert!(error.to_string().contains("has a trial running"));
    refusal(other.restore_keys(desk.id).wait().unwrap_err());
    let macros = other.delete_macro(desk.id, "0000000000000001".to_owned().try_into().unwrap());
    refusal(macros.wait().unwrap_err());
    assert_eq!(desk.keyboard.changes(), 1);
    desk.service().answer_trial(true).wait().unwrap();
    assert_eq!(desk.stage(), TrialStage::Kept);
}

/// A made-up Razer mouse with a trial of its own, and the service that has read its settings.
fn razer(product: u16) -> (Mouse, InputDevices, DeviceId, tempfile::TempDir) {
    let mouse = Mouse::new();
    mouse.with(|m| m.product = product);
    let dir = tempfile::tempdir().unwrap();
    let clock = Clock::fixed(Timestamp::from_millis(0));
    let bus = Box::new(mouse.clone());
    let service = InputDevices::on(bus, [7; 32], clock, Arc::new(|| {}), true).unwrap();
    service.keep_backups_in(dir.path());
    service.listed().wait().unwrap();
    let id = service.snapshots()[0].peripheral.id;
    service.read_settings(id).wait().unwrap();
    (mouse, service, id, dir)
}

#[test]
fn another_stored_profile_is_used_until_a_no_and_can_be_chosen_after_a_yes() {
    let (mouse, service, id, _dir) = razer(0x00A7);
    assert_eq!(service.trials(id).can, [Trial::Profile]);
    let second = InputSetting::Profile(1);
    assert!(service.set(id, second.clone()).wait().is_err());
    service.try_it(id, Trial::Profile, 1).wait().unwrap();
    assert_eq!(mouse.with(|m| m.profile), 2);
    assert_eq!(service.trial().unwrap().old, "stored profile 1");
    service.answer_trial(false).wait().unwrap();
    assert_eq!(mouse.with(|m| m.profile), 1);
    let view = service.trial().unwrap();
    assert_eq!(view.stage, TrialStage::Back(Because::No));
    let report = view.report.unwrap();
    assert!(report.contains("Firmware: 2.53\n"), "{report}");
    assert!(
        report.contains("Tried: another stored profile\n"),
        "{report}"
    );
    service.try_it(id, Trial::Profile, 1).wait().unwrap();
    service.answer_trial(true).wait().unwrap();
    assert_eq!(service.trials(id).can, []);
    let third = InputSetting::Profile(2);
    let end = service.set(id, third).wait();
    assert_eq!(end, Ok(WriteOutcome::Confirmed));
    assert_eq!(mouse.with(|m| m.profile), 3);
}

#[test]
fn nobody_is_asked_about_a_light_that_is_dark() {
    let (mouse, service, id, dir) = razer(0x00D6);
    mouse.with(|m| m.says.insert((0x0F84, 1, 4), vec![1, 4, 0]));
    let end = service.try_it(id, Trial::LogoLight, 1).wait();
    assert!(end.unwrap_err().to_string().contains("dark"));
    assert_eq!((mouse.with(|m| m.writes), service.trial()), (0, None));
    assert!(!dir.path().join("trials.json").exists());
    // Its brightness can be tried then.
    service.try_it(id, Trial::LogoBrightness, 1).wait().unwrap();
    assert_eq!(service.trial().unwrap().old, "brightness 0%");
    service.answer_trial(false).wait().unwrap();
    let now = mouse.with(|m| m.says[&(0x0F84, 1, 4)][2]);
    assert_eq!(now, 0);
}
