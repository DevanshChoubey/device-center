//! Synthetic screen reports derived from `SteelSeries` GG via Ven0m0/steelseriesgg-rs 15572915,
//! docs/development/gg-keyboard-apis.md L98–113 and L161–200 (see input-id-audit.md).
//! No reply exists. The service may report only that it handed each report to the system.

use super::*;
use dc_core::Timestamp;
use dc_protocol::input::{Frame, find};
use dc_transport::input::HidError;
use picture::Picture;
use std::sync::Barrier;

#[derive(Default)]
struct State {
    frames: Vec<Vec<u8>>,
    opens: usize,
    fail_open: Option<HidError>,
    fail: Vec<usize>,
    paused: Option<Arc<Barrier>>,
    replaced: bool,
}

#[derive(Clone)]
struct Keyboard {
    product: u16,
    firmware: Option<u16>,
    state: Arc<Mutex<State>>,
}

impl Keyboard {
    fn new(product: u16, firmware: Option<u16>) -> Self {
        Self {
            product,
            firmware,
            state: Arc::default(),
        }
    }

    fn tkl() -> Self {
        Self::new(0x1628, None)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap()
    }

    fn start(&self, dir: &std::path::Path, active: bool) -> (InputDevices, Clock, DeviceId) {
        let clock = Clock::fixed(Timestamp::from_millis(1_000));
        let service = InputDevices::on(
            Box::new(self.clone()),
            [7; 32],
            clock.clone(),
            Arc::new(|| {}),
            active,
        )
        .unwrap();
        service.keep_backups_in(dir);
        service.listed().wait().unwrap();
        let id = service.snapshots()[0].peripheral.id;
        (service, clock, id)
    }

    fn check_tkl(&self) {
        let state = self.state();
        assert_eq!((state.opens, state.frames.len()), (1, 2));
        assert_eq!(&state.frames[0][..3], &[0x1F, 0x81, 0x80]);
        assert_eq!(&state.frames[1][..3], &[0, 0x1F, 0x82]);
    }
}

impl InputBus for Keyboard {
    fn interfaces(&self) -> Result<Vec<Interface>, HidError> {
        let ids = (0x1038, self.product);
        Ok(vec![Interface {
            model: find(ids.0, ids.1).unwrap(),
            ids,
            name: None,
            identity: b"made-up".to_vec(),
            node: if self.state().replaced {
                "replacement"
            } else {
                "original"
            }
            .to_owned(),
            layout: None,
        }])
    }

    fn open(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        Ok(Box::new(Presence(Vec::new())))
    }

    fn open_screen(&self, _: &Interface) -> Result<Box<dyn InputLink>, HidError> {
        let paused = {
            let mut state = self.state();
            state.opens = state.opens.saturating_add(1);
            if let Some(error) = state.fail_open.take() {
                return Err(error);
            }
            state.paused.take()
        };
        if let Some(ready) = paused {
            ready.wait();
            ready.wait();
        }
        Ok(Box::new(self.clone()))
    }
}

// As in tests_apex.rs: the 1628 is identified by the normal key query before
// the dedicated screen handle can be opened.
struct Presence(Vec<u8>);

impl InputLink for Presence {
    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let bytes = frame.bytes();
        assert_eq!(bytes[0], 0xB6);
        self.0 = vec![0xB6, 0, 0, bytes[2]];
        for field in bytes[3..].as_chunks::<6>().0.iter().take(bytes[2].into()) {
            self.0.extend([field[0], 0x51, field[0], 0, 0, 0]);
        }
        self.0.resize(644, 0);
        Ok(())
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        Ok(self.0.clone())
    }
}

impl InputLink for Keyboard {
    fn firmware(&self) -> Option<u16> {
        self.firmware
    }

    fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
        let mut state = self.state();
        state.frames.push(frame.bytes().to_owned());
        if state.fail.contains(&state.frames.len()) {
            Err(HidError::Unplugged)
        } else {
            Ok(())
        }
    }

    fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
        panic!("a screen write never asks for a reply");
    }
}

fn picture() -> Picture {
    let mut rows = [0; 640];
    rows[0] = 0x80;
    Picture::from_bytes(rows)
}

#[test]
fn expires_without_blocking_the_service_or_claiming_device_state() {
    let dir = tempfile::tempdir().unwrap();
    let board = Keyboard::tkl();
    let (service, clock, id) = board.start(dir.path(), true);
    let before = service.snapshots();
    assert!(has_screen(&before[0]));
    let preview = service.send_picture(id, picture());
    assert_eq!(preview.sent.wait(), Ok(clock.now()));
    assert_eq!(
        service.send_picture(id, picture()).sent.wait(),
        Err(ApiError::WritePending)
    );
    assert_eq!(
        service.release_screen(id).wait(),
        Err(ApiError::WritePending)
    );
    clock.advance(29_999);
    service.listed().wait().unwrap();
    assert!(preview.release.poll().is_none());
    assert_eq!(service.snapshots(), before);
    assert!(service.last_sent(id).is_none() && !service.can_keep(id));
    clock.advance(1);
    service.listed().wait().unwrap();
    assert_eq!(preview.release.wait(), Ok(()));
    board.check_tkl();
}

#[test]
fn stop_and_drop_release_once_even_when_repeated() {
    for stop in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let board = Keyboard::tkl();
        let (service, _, id) = board.start(dir.path(), true);
        let preview = service.send_picture(id, picture());
        service.listed().wait().unwrap();
        assert!(matches!(preview.sent.poll(), Some(Ok(_))));
        if stop {
            preview.stop();
            preview.stop();
            preview.release.wait().unwrap();
        } else {
            drop(preview);
        }
        service.listed().wait().unwrap();
        board.check_tkl();
    }
}

#[test]
fn shutdown_and_switch_to_passive_release_on_the_original_handle() {
    for shutdown in [true, false] {
        let dir = tempfile::tempdir().unwrap();
        let board = Keyboard::tkl();
        let (service, _, id) = board.start(dir.path(), true);
        let preview = service.send_picture(id, picture());
        preview.sent.wait().unwrap();
        board.state().replaced = true;
        if shutdown {
            drop(service);
        } else {
            service.open_devices(false);
            service.listed().wait().unwrap();
        }
        preview.release.wait().unwrap();
        board.check_tkl();
    }
}

#[test]
fn cancellation_while_opening_sends_nothing_and_clears_the_pending_write() {
    let dir = tempfile::tempdir().unwrap();
    let board = Keyboard::tkl();
    let (service, _, id) = board.start(dir.path(), true);
    let opened = Arc::new(Barrier::new(2));
    board.state().paused = Some(Arc::clone(&opened));
    let preview = service.send_picture(id, picture());
    opened.wait();
    preview.stop();
    opened.wait();
    assert!(preview.sent.wait().is_err());
    assert_eq!(board.state().frames.len(), 0);
    service.release_screen(id).wait().unwrap();
    assert_eq!(board.state().frames.len(), 1);
}

#[test]
fn an_uncertain_send_triggers_one_release_and_a_failed_release_is_never_retried() {
    for fail in [1, 2] {
        let dir = tempfile::tempdir().unwrap();
        let board = Keyboard::tkl();
        let (service, _, id) = board.start(dir.path(), true);
        board.state().fail = vec![fail];
        let preview = service.send_picture(id, picture());
        service.listed().wait().unwrap();
        assert_eq!(preview.sent.poll().unwrap().is_err(), fail == 1);
        preview.stop();
        assert!(preview.release.wait().is_err());
        drop(service);
        board.check_tkl();
    }
}

#[test]
fn firmware_gate_applies_to_pictures_and_manual_recovery() {
    let dir = tempfile::tempdir().unwrap();
    for firmware in [None, Some(0x0415), Some(0x0416)] {
        let board = Keyboard::new(0x1640, firmware);
        let (service, _, id) = board.start(dir.path(), true);
        let preview = service.send_picture(id, picture());
        let accepted = firmware == Some(0x0416);
        service.listed().wait().unwrap();
        assert_eq!(preview.sent.poll().unwrap().is_ok(), accepted);
        preview.stop();
        assert_eq!(preview.release.wait().is_ok(), accepted);
        assert_eq!(service.release_screen(id).wait().is_ok(), accepted);
        let state = board.state();
        if accepted {
            assert_eq!(state.frames.len(), 3);
            assert_eq!(&state.frames[0][..2], &[0x61, 1]);
            for frame in &state.frames[1..] {
                assert_eq!(&frame[..2], &[0, 0x69]);
            }
        } else {
            assert_eq!(state.frames.len(), 0);
        }
    }
}

#[test]
fn wrong_model_passive_service_and_replaced_interface_never_open_a_screen() {
    let dir = tempfile::tempdir().unwrap();
    for (product, active, replaced) in [
        (0x1614, true, false),
        (0x1628, false, false),
        (0x1628, true, true),
    ] {
        let board = Keyboard::new(product, Some(0x0416));
        let (service, _, id) = board.start(dir.path(), active);
        board.state().replaced = replaced;
        assert!(service.send_picture(id, picture()).sent.wait().is_err());
        assert!(service.release_screen(id).wait().is_err());
        assert_eq!(board.state().opens, 0);
    }
}

#[test]
fn another_client_cannot_overwrite_or_release_a_running_preview() {
    let dir = tempfile::tempdir().unwrap();
    let board = Keyboard::tkl();
    let (first, _, id) = board.start(dir.path(), true);
    let (second, _, _) = board.start(dir.path(), true);
    let preview = first.send_picture(id, picture());
    first.listed().wait().unwrap();
    assert!(matches!(preview.sent.poll(), Some(Ok(_))));
    assert!(second.send_picture(id, picture()).sent.wait().is_err());
    assert!(second.release_screen(id).wait().is_err());
    preview.stop();
    preview.release.wait().unwrap();
    board.check_tkl();
    second.release_screen(id).wait().unwrap();
    assert_eq!(board.state().frames.len(), 3);
}

// A different client can read keys between the two screen reports. No USB
// write is attempted before it finishes, even on exit.
#[test]
fn cancellation_keeps_the_original_handle_while_another_client_has_the_turn() {
    let dir = tempfile::tempdir().unwrap();
    let board = Keyboard::tkl();
    let (service, _, id) = board.start(dir.path(), true);
    let (other, _, _) = board.start(dir.path(), true);
    let preview = service.send_picture(id, picture());
    service.listed().wait().unwrap();
    let turn = other.shared.turn().unwrap();
    preview.stop();
    service.listed().wait().unwrap();
    assert!(preview.release.poll().is_none());
    assert_eq!(board.state().frames.len(), 1);
    assert!(service.shared.changing().contains(&id));
    drop(turn);
    preview.release.wait().unwrap();
    board.check_tkl();
}

#[test]
fn shutdown_keeps_the_screen_until_the_keyboard_turn_is_available() {
    let dir = tempfile::tempdir().unwrap();
    let board = Keyboard::tkl();
    let (service, _, id) = board.start(dir.path(), true);
    let (other, _, _) = board.start(dir.path(), true);
    let preview = service.send_picture(id, picture());
    service.listed().wait().unwrap();
    let turn = other.shared.turn().unwrap();
    preview.stop();
    service.listed().wait().unwrap();
    assert!(preview.release.poll().is_none());
    let shared = Arc::clone(&service.shared);
    let shutdown = std::thread::spawn(move || drop(service));
    while !shared.stop.load(Ordering::Relaxed) {
        std::thread::yield_now();
    }
    drop(turn);
    shutdown.join().unwrap();
    preview.release.wait().unwrap();
    board.check_tkl();
}

#[test]
fn failed_picture_and_failed_release_give_specific_recovery_instructions() {
    let dir = tempfile::tempdir().unwrap();
    let board = Keyboard::tkl();
    let (service, _, id) = board.start(dir.path(), true);
    board.state().fail = vec![1, 2];
    let preview = service.send_picture(id, picture());
    let error = preview.sent.wait().unwrap_err();
    assert!(screen_may_need_release(&error));
    assert!(!screen_may_need_release(&ApiError::NotConnected));
    assert!(error.to_string().contains("Reconnect the USB cable"));
    drop(service);
    board.check_tkl();
}

#[test]
fn unsupported_screen_reports_do_not_invalidate_a_working_keyboard() {
    let dir = tempfile::tempdir().unwrap();
    let board = Keyboard::tkl();
    let (service, _, id) = board.start(dir.path(), true);
    service.read_keys(id).wait().unwrap();
    let before = service.snapshots();
    assert_eq!(before[0].state, InputState::On);
    assert!(before[0].keys.is_some());
    board.state().fail_open = Some(HidError::NotTheListedInterface);
    let failure = service.send_picture(id, picture()).sent.wait().unwrap_err();
    assert!(failure.to_string().contains("screen"));
    assert_eq!(service.snapshots(), before);
    board.state().fail_open = Some(HidError::Unplugged);
    assert_eq!(
        service.release_screen(id).wait(),
        Err(ApiError::NotConnected)
    );
    assert_eq!(service.snapshots()[0].state, InputState::Unplugged);
    assert_eq!(board.state().frames.len(), 0);
}
