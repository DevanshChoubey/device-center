//! Temporary software mode on the wired Ironclaw. The recovery record belongs
//! to a device identity, and is created before the first mode-changing report.

use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::PoisonError;
use std::sync::atomic::{AtomicBool, Ordering};

use dc_core::DeviceId;
use dc_protocol::input::Model;
use dc_protocol::input::corsair::ironclaw::{HARDWARE, Request, SOFTWARE, Setting};
use dc_transport::input::{InputLink, Interface};

use super::settings::Desk;
use super::{InputSetting, LightZone, Shared, exchange, hear};
use crate::{ApiError, WriteOutcome};

const STORAGE: &str = "Device Center could not save the mouse's recovery record. Check that its data folder is writable.";
pub(super) const RESTORE: &str = "The mouse may still be in software mode and clicks may stop. Close iCUE, then refresh the mouse in Device Center or reconnect its cable.";
const BUSY: &str = "The mouse did not confirm hardware mode. Close iCUE and reconnect its cable before changing a setting.";
const VALUE: &str =
    "The mouse did not confirm its previous setting. Refresh the mouse and try again.";
const OPEN: &str = "The mouse could not be reached. Refresh the mouse and try again.";
const RECORD: &[u8] = b"Device Center Ironclaw hardware-mode recovery v1\n";

fn refused(reason: &'static str) -> ApiError {
    ApiError::Refused { reason }
}

impl Shared {
    fn ironclaw_note(&self, id: DeviceId) -> Option<PathBuf> {
        let path = self.turns.lock().unwrap_or_else(PoisonError::into_inner);
        Some(
            path.as_ref()?
                .parent()?
                .join(format!("ironclaw-{id}.restore")),
        )
    }
}

fn save_note(path: &Path) -> Result<(), ApiError> {
    use std::io::Write;

    let save = || -> std::io::Result<()> {
        fs::create_dir_all(path.parent().ok_or(std::io::ErrorKind::NotFound)?)?;
        let mut file = File::create_new(path)?;
        file.write_all(RECORD)?;
        file.sync_all()?;
        #[cfg(unix)]
        File::open(path.parent().ok_or(std::io::ErrorKind::NotFound)?)?.sync_all()?;
        Ok(())
    };
    save().map_err(|_| refused(STORAGE))
}

fn has_note(path: &Path) -> Result<bool, ApiError> {
    // A partially written record still means this identity may owe a restore.
    // We never need to interpret or trust bytes from the record.
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.is_file() => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Ok(_) | Err(_) => Err(refused(STORAGE)),
    }
}

struct Talk<'a> {
    model: &'a Model,
    link: &'a mut dyn InputLink,
    stop: &'a AtomicBool,
}

impl Talk<'_> {
    fn ask(&mut self, request: Request) -> Option<u16> {
        if self.stop.load(Ordering::Relaxed) {
            return None;
        }
        let next = request.exchange(self.model).ok()?;
        let report = exchange(self.link, &next, self.stop).ok()??;
        let mut answer = None;
        hear(report, |bytes| answer = request.answer(bytes));
        answer
    }

    // Bragi GET replies have no property ID. Require two solicited replies
    // with identical values rather than using a singleton as confirmation.
    fn twice(&mut self, request: Request) -> Option<u16> {
        let first = self.ask(request)?;
        (self.ask(request)? == first).then_some(first)
    }

    fn restore(&mut self) -> bool {
        // Once entry might have happened, shutdown cannot interrupt restoration.
        let finish = AtomicBool::new(false);
        let mut talk = Talk {
            model: self.model,
            link: self.link,
            stop: &finish,
        };
        let _ack = talk.ask(Request::Restore);
        talk.twice(Request::Mode) == Some(HARDWARE)
    }
}

fn recover(
    talk: &mut Talk<'_>,
    note: &Path,
    guard: impl FnOnce() -> Result<(), ApiError>,
) -> Result<(), ApiError> {
    match talk.twice(Request::Mode) {
        Some(HARDWARE) => {}
        Some(SOFTWARE) => {
            guard()?;
            if !talk.restore() {
                return Err(refused(RESTORE));
            }
        }
        _ => return Err(refused(RESTORE)),
    }
    fs::remove_file(note).map_err(|_| refused(STORAGE))
}

fn accepted(setting: Setting, raw: u16) -> bool {
    match setting {
        Setting::Brightness => raw <= 1000,
        Setting::Stage => raw <= 2,
    }
}

fn transaction(
    talk: &mut Talk<'_>,
    note: &Path,
    setting: Setting,
    target: u16,
    writes: &mut usize,
    mut guard: impl FnMut() -> Result<(), ApiError>,
) -> Result<WriteOutcome, ApiError> {
    let previous = talk
        .twice(Request::Read(setting))
        .filter(|&old| accepted(setting, old))
        .ok_or_else(|| refused(VALUE))?;
    if talk.twice(Request::Mode) != Some(HARDWARE) {
        return Err(refused(BUSY));
    }
    if previous == target {
        return Ok(WriteOutcome::Confirmed);
    }
    guard()?;
    if talk.stop.load(Ordering::Relaxed) {
        return Err(ApiError::Shutdown);
    }
    save_note(note)?;

    // The record exists before checking again, so a wake while syncing it
    // cannot let the enter command cross the cooldown.
    if let Err(error) = guard() {
        fs::remove_file(note).map_err(|_| refused(STORAGE))?;
        return Err(error);
    }
    *writes = writes.saturating_add(1);
    let entered = talk.ask(Request::Enter).is_some() && talk.twice(Request::Mode) == Some(SOFTWARE);
    // Match an acknowledgment and an independent post-restore readback.
    let wrote = if entered && !talk.stop.load(Ordering::Relaxed) && guard().is_ok() {
        *writes = writes.saturating_add(1);
        talk.ask(Request::Write(setting, target)).is_some()
    } else {
        false
    };
    if guard().is_err() {
        return Err(refused(RESTORE));
    }
    *writes = writes.saturating_add(1);
    if !talk.restore() {
        return Err(refused(RESTORE));
    }
    fs::remove_file(note).map_err(|_| refused(STORAGE))?;

    let confirmed = wrote && talk.twice(Request::Read(setting)) == Some(target);
    Ok(if confirmed {
        WriteOutcome::Confirmed
    } else {
        WriteOutcome::NotConfirmed
    })
}

impl Desk<'_> {
    pub(super) fn recover_ironclaw(
        &self,
        interface: &Interface,
        id: DeviceId,
    ) -> Result<(), ApiError> {
        let Some(path) = self.shared.ironclaw_note(id) else {
            return Ok(());
        };
        if !has_note(&path)? {
            return Ok(());
        }
        if !self.shared.has_turn() {
            return Err(refused(RESTORE));
        }
        let mut link = self.bus.open(interface).map_err(|_| refused(RESTORE))?;
        let mut talk = Talk {
            model: interface.model,
            link: &mut *link,
            stop: self.stop(),
        };
        recover(&mut talk, &path, || self.corsair_wake.borrow_mut().check())
    }

    pub(super) fn change_ironclaw(
        &self,
        interface: &Interface,
        id: DeviceId,
        setting: &InputSetting,
        writes: &mut usize,
    ) -> Result<WriteOutcome, ApiError> {
        let (setting, target) = if let InputSetting::Brightness(LightZone::Whole, percent) = setting
            && *percent <= 100
        {
            (Setting::Brightness, u16::from(*percent).saturating_mul(10))
        } else if let InputSetting::DpiActive(stage) = setting
            && *stage <= 2
        {
            (Setting::Stage, u16::from(*stage))
        } else {
            return Err(refused(VALUE));
        };
        self.recover_ironclaw(interface, id)?;
        if !self.shared.has_turn() {
            return Err(refused(STORAGE));
        }
        let path = self
            .shared
            .ironclaw_note(id)
            .ok_or_else(|| refused(STORAGE))?;
        let mut link = self.bus.open(interface).map_err(|_| refused(OPEN))?;
        let mut talk = Talk {
            model: interface.model,
            link: &mut *link,
            stop: self.stop(),
        };
        transaction(&mut talk, &path, setting, target, writes, || {
            self.corsair_wake.borrow_mut().check()
        })
    }
}

#[cfg(test)]
mod tests {
    use dc_protocol::input::{Frame, find};
    use dc_transport::input::HidError;

    use super::*;

    // Synthetic device and failures. The wired address, reply shape,
    // brightness and mode properties come from OpenMouse commit 1fc5be73.
    #[derive(Debug)]
    struct Mouse {
        mode: u16,
        brightness: u16,
        response: Vec<u8>,
        commands: Vec<(u8, u8, u16)>,
        lose_enter_ack: bool,
        refuse_restore: bool,
    }

    impl Default for Mouse {
        fn default() -> Self {
            Self {
                mode: HARDWARE,
                brightness: 310,
                response: Vec::new(),
                commands: Vec::new(),
                lose_enter_ack: false,
                refuse_restore: false,
            }
        }
    }

    impl InputLink for Mouse {
        fn send(&mut self, frame: &Frame) -> Result<(), HidError> {
            let &[0, 8, command, property, 0, lo, hi] = frame.bytes().first_chunk::<7>().unwrap()
            else {
                panic!("unexpected wired request");
            };
            let argument = u16::from_le_bytes([lo, hi]);
            self.commands.push((command, property, argument));
            self.response.clear();
            let value = match (command, property, argument) {
                (2, 2, 0) => self.brightness,
                (2, 3, 0) => self.mode,
                (1, 3, SOFTWARE) => {
                    self.mode = SOFTWARE;
                    if self.lose_enter_ack {
                        return Ok(());
                    }
                    0
                }
                (1, 3, HARDWARE) => {
                    if !self.refuse_restore {
                        self.mode = HARDWARE;
                    }
                    0
                }
                (1, 2, value) if self.mode == SOFTWARE => {
                    self.brightness = value;
                    0
                }
                other => panic!("unexpected command {other:?}"),
            };
            let [lo, hi] = value.to_le_bytes();
            self.response = vec![0, 0, command, 0, lo, hi];
            self.response.resize(65, 0);
            Ok(())
        }

        fn fetch(&mut self) -> Result<Vec<u8>, HidError> {
            Ok(std::mem::take(&mut self.response))
        }
    }

    fn apply(mouse: &mut Mouse, note: &Path, writes: &mut usize) -> Result<WriteOutcome, ApiError> {
        super::super::talk::QUICK.set(true);
        let stop = AtomicBool::new(false);
        let model = find(0x1B1C, 0x1B4C).unwrap();
        transaction(
            &mut Talk {
                model,
                link: mouse,
                stop: &stop,
            },
            note,
            Setting::Brightness,
            750,
            writes,
            || Ok(()),
        )
    }

    #[test]
    fn verifies_the_setting_only_after_restoring_hardware_mode() {
        let mut mouse = Mouse::default();
        let dir = tempfile::tempdir().unwrap();
        let note = dir.path().join("owed");
        let mut writes = 0;
        assert_eq!(
            apply(&mut mouse, &note, &mut writes),
            Ok(WriteOutcome::Confirmed)
        );
        assert_eq!((mouse.mode, mouse.brightness, writes), (HARDWARE, 750, 3));
        assert!(!note.exists());
        assert_eq!(
            &mouse.commands[4..],
            &[
                (1, 3, SOFTWARE),
                (2, 3, 0),
                (2, 3, 0),
                (1, 2, 750),
                (1, 3, HARDWARE),
                (2, 3, 0),
                (2, 3, 0),
                (2, 2, 0),
                (2, 2, 0)
            ]
        );
    }

    #[test]
    fn missing_mode_ack_still_restores_without_writing_the_setting() {
        let mut mouse = Mouse {
            lose_enter_ack: true,
            ..Mouse::default()
        };
        let dir = tempfile::tempdir().unwrap();
        let note = dir.path().join("owed");
        let mut writes = 0;
        assert_eq!(
            apply(&mut mouse, &note, &mut writes),
            Ok(WriteOutcome::NotConfirmed)
        );
        assert_eq!((mouse.mode, mouse.brightness, writes), (HARDWARE, 310, 2));
        assert!(!note.exists());
    }

    #[test]
    fn failure_to_restore_keeps_the_record_and_does_not_confirm_the_write() {
        let mut mouse = Mouse {
            refuse_restore: true,
            ..Mouse::default()
        };
        let dir = tempfile::tempdir().unwrap();
        let note = dir.path().join("owed");
        let mut writes = 0;
        assert_eq!(apply(&mut mouse, &note, &mut writes), Err(refused(RESTORE)));
        assert_eq!((mouse.mode, mouse.brightness, writes), (SOFTWARE, 750, 3));
        assert!(note.exists());
        mouse.refuse_restore = false;
        let stop = AtomicBool::new(false);
        let model = find(0x1B1C, 0x1B4C).unwrap();
        recover(
            &mut Talk {
                model,
                link: &mut mouse,
                stop: &stop,
            },
            &note,
            || Ok(()),
        )
        .unwrap();
        assert_eq!(mouse.mode, HARDWARE);
        assert!(!note.exists());
    }

    #[test]
    fn recovery_with_unknown_mode_sends_no_restore() {
        super::super::talk::QUICK.set(true);
        let mut mouse = Mouse {
            mode: 99,
            ..Mouse::default()
        };
        let dir = tempfile::tempdir().unwrap();
        let note = dir.path().join("owed");
        save_note(&note).unwrap();
        let stop = AtomicBool::new(false);
        let model = find(0x1B1C, 0x1B4C).unwrap();
        assert_eq!(
            recover(
                &mut Talk {
                    model,
                    link: &mut mouse,
                    stop: &stop
                },
                &note,
                || Ok(())
            ),
            Err(refused(RESTORE))
        );
        assert_eq!(mouse.commands, [(2, 3, 0), (2, 3, 0)]);
        assert!(note.exists());
    }
}
