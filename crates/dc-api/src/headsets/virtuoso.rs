//! Scoped hardware-mode restoration for the Corsair Virtuoso XT receiver.

use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use dc_core::{DeviceId, Timestamp};
use dc_protocol::headsets::guard::virtuoso::{Property, Reply, Request, encode, reply};
use dc_transport::hid::{Dongle, HidBus, HidLink};

use crate::corsair_wake::WakeGuard;
use crate::{ApiError, WriteOutcome};

/// Warning to show before asking the headset to enter temporary software mode.
pub const VIRTUOSO_WARNING: &str = "Changing these settings on your Corsair Virtuoso RGB Wireless XT can cause a short pop. Take the headset off first and close iCUE or any other headset control app. The settings were tested on an XT by HeadsetControl. Device Center has not tested them on the headset.";

const NOTE: &[u8] = b"Virtuoso XT hardware mode v1\n";
const QUIET: Duration = Duration::from_millis(70);
const READ_SLICE: Duration = Duration::from_millis(100);
const NO_REPLY: ApiError = ApiError::Refused {
    reason: "the Virtuoso XT did not confirm the property",
};
const RECOVERY: ApiError = ApiError::Refused {
    reason: "hardware mode has not been confirmed on the Virtuoso XT; use Try now to restore it",
};
const JOURNAL: ApiError = ApiError::Refused {
    reason: "Device Center could not safely record Virtuoso XT hardware-mode recovery",
};

/// An approved setting on the Virtuoso RGB Wireless XT through its receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VirtuosoSetting {
    /// Stored sidetone level from zero through 100 percent. Does not switch the microphone state.
    Sidetone,
    /// Minutes of inactivity before shutdown (zero disables the timer).
    PowerOff,
    /// Lighting brightness, zero or 100 percent.
    Brightness,
}

impl VirtuosoSetting {
    fn allows(self, value: u8) -> bool {
        match self {
            Self::Sidetone => value <= 100,
            Self::PowerOff => value <= 90,
            Self::Brightness => matches!(value, 0 | 100),
        }
    }
}

/// Values read from the Virtuoso XT on its last successful refresh.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VirtuosoState {
    /// Stored sidetone level in percent.
    pub sidetone: Option<u8>,
    /// Minutes until the headset switches off; zero when disabled.
    pub power_off: Option<u8>,
    /// Lighting brightness in percent.
    pub brightness: Option<u8>,
    /// When the current values were read.
    pub read_at: Option<Timestamp>,
    /// A previous transaction may have left the headset in software mode.
    pub recovery_pending: bool,
}

/// A per-device advisory lock and crash-surviving recovery note shared by the app and CLI.
pub(super) struct Recovery {
    _lock: File,
    note: PathBuf,
}

impl Recovery {
    pub(super) fn lock(dir: &Path, id: DeviceId) -> Result<Self, ApiError> {
        fs::create_dir_all(dir).map_err(|_| JOURNAL)?;
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let lock = options
            .open(dir.join(format!("{id}.lock")))
            .map_err(|_| JOURNAL)?;
        match lock.try_lock() {
            Ok(()) => Ok(Self {
                _lock: lock,
                note: dir.join(format!("{id}.pending")),
            }),
            Err(TryLockError::WouldBlock) => Err(ApiError::ControlChannelBusy),
            Err(TryLockError::Error(_)) => Err(JOURNAL),
        }
    }

    pub(super) fn pending(&self) -> Result<bool, ApiError> {
        self.note.try_exists().map_err(|_| JOURNAL)
    }

    fn arm(&self) -> Result<(), ApiError> {
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt as _;
            options.mode(0o600);
        }
        let mut note = options.open(&self.note).map_err(|_| JOURNAL)?;
        note.write_all(NOTE).map_err(|_| JOURNAL)?;
        note.sync_all().map_err(|_| JOURNAL)?;
        #[cfg(unix)]
        self.sync()?;
        Ok(())
    }

    fn check_note(&self) -> Result<(), ApiError> {
        let file = File::open(&self.note).map_err(|_| JOURNAL)?;
        let mut contents = Vec::with_capacity(NOTE.len().saturating_add(1));
        file.take(u64::try_from(NOTE.len()).unwrap_or(64).saturating_add(1))
            .read_to_end(&mut contents)
            .map_err(|_| JOURNAL)?;
        if contents != NOTE {
            // Keep the complete damaged file aside while leaving the pending name present
            // throughout the operation. It can then be removed after verified recovery.
            fs::hard_link(&self.note, self.note.with_extension("quarantine"))
                .map_err(|_| JOURNAL)?;
            #[cfg(unix)]
            self.sync()?;
        }
        Ok(())
    }

    fn clear(&self) -> Result<(), ApiError> {
        fs::remove_file(&self.note).map_err(|_| JOURNAL)?;
        #[cfg(unix)]
        self.sync()?;
        Ok(())
    }

    #[cfg(unix)]
    fn sync(&self) -> Result<(), ApiError> {
        File::open(self.note.parent().ok_or(JOURNAL)?)
            .and_then(|dir| dir.sync_all())
            .map_err(|_| JOURNAL)?;
        Ok(())
    }
}

struct Exchange<'a> {
    link: Box<dyn HidLink>,
    dongle: &'a Dongle,
    stop: &'a AtomicBool,
}

impl<'a> Exchange<'a> {
    fn open(bus: &dyn HidBus, dongle: &'a Dongle, stop: &'a AtomicBool) -> Result<Self, ApiError> {
        let link = bus.open(dongle).map_err(|error| hid_failure(&error))?;
        Ok(Self { link, dongle, stop })
    }

    fn send(&mut self, request: Request, wake: Option<&mut WakeGuard>) -> Result<Reply, ApiError> {
        let frame = encode(self.dongle.model, self.dongle.product, request).map_err(|_| {
            ApiError::InvalidValue {
                what: "Virtuoso XT property",
            }
        })?;
        let mut quiet = false;
        for _ in 0..16 {
            if self.stop.load(Ordering::Relaxed) {
                return Err(ApiError::NotConnected);
            }
            if self
                .link
                .read(QUIET)
                .map_err(|error| hid_failure(&error))?
                .is_none()
            {
                quiet = true;
                break;
            }
        }
        if !quiet {
            return Err(ApiError::ControlChannelBusy);
        }
        if let Some(wake) = wake {
            wake.check()?;
        }
        self.link
            .write(&frame)
            .map_err(|error| hid_failure(&error))?;
        for _ in 0..12 {
            if self.stop.load(Ordering::Relaxed) {
                return Err(ApiError::NotConnected);
            }
            if let Some(bytes) = self
                .link
                .read(READ_SLICE)
                .map_err(|error| hid_failure(&error))?
                && let Some(response) = reply(request, &bytes)
            {
                return Ok(response);
            }
        }
        Err(NO_REPLY)
    }

    // Two matching replies reduce the chance of mistaking a late anonymous report for
    // the mode, including replies left by the battery poll or a failed prior transaction.
    fn mode(&mut self) -> Result<u32, ApiError> {
        let first = self.get(Property::Mode)?;
        let second = self.get(Property::Mode)?;
        if first == second && matches!(first, 1 | 2) {
            Ok(first)
        } else {
            Err(NO_REPLY)
        }
    }

    fn get(&mut self, property: Property) -> Result<u32, ApiError> {
        match self.send(Request::Get(property), None)? {
            Reply::Value(value) => Ok(value),
            Reply::Refused | Reply::Accepted => Err(NO_REPLY),
        }
    }

    fn set(
        &mut self,
        wake: &mut WakeGuard,
        property: Property,
        value: u32,
    ) -> Result<(), ApiError> {
        match self.send(Request::Set(property, value), Some(wake))? {
            Reply::Accepted => Ok(()),
            Reply::Refused | Reply::Value(_) => Err(NO_REPLY),
        }
    }

    fn read_once(&mut self, setting: VirtuosoSetting) -> Result<u8, ApiError> {
        match setting {
            VirtuosoSetting::Sidetone => percent(self.get(Property::Sidetone)?),
            VirtuosoSetting::Brightness => percent(self.get(Property::Brightness)?),
            VirtuosoSetting::PowerOff => match self.get(Property::SleepEnabled)? {
                0 => Ok(0),
                1 => {
                    let delay = self.get(Property::SleepDelay)?;
                    if delay.is_multiple_of(60_000) && (60_000..=5_400_000).contains(&delay) {
                        u8::try_from(delay / 60_000).map_err(|_| NO_REPLY)
                    } else {
                        Err(NO_REPLY)
                    }
                }
                _ => Err(NO_REPLY),
            },
        }
    }

    fn read(&mut self, setting: VirtuosoSetting) -> Result<u8, ApiError> {
        let first = self.read_once(setting)?;
        if first == self.read_once(setting)? {
            Ok(first)
        } else {
            Err(NO_REPLY)
        }
    }

    fn change(
        &mut self,
        wake: &mut WakeGuard,
        setting: VirtuosoSetting,
        value: u8,
        previous: u8,
    ) -> Result<(), ApiError> {
        match setting {
            VirtuosoSetting::Sidetone => self.set(
                wake,
                Property::Sidetone,
                u32::from(value).saturating_mul(10),
            ),
            VirtuosoSetting::Brightness => self.set(
                wake,
                Property::Brightness,
                u32::from(value).saturating_mul(10),
            ),
            VirtuosoSetting::PowerOff => {
                if value != 0 {
                    self.set(
                        wake,
                        Property::SleepDelay,
                        u32::from(value).saturating_mul(60_000),
                    )?;
                }
                if (previous == 0) != (value == 0) {
                    self.set(wake, Property::SleepEnabled, u32::from(value != 0))?;
                }
                Ok(())
            }
        }
    }
}

fn percent(raw: u32) -> Result<u8, ApiError> {
    if raw <= 1000 && raw.is_multiple_of(10) {
        u8::try_from(raw / 10).map_err(|_| NO_REPLY)
    } else {
        Err(NO_REPLY)
    }
}

fn hid_failure(error: &dc_transport::hid::HidError) -> ApiError {
    use dc_transport::hid::HidError;
    match error {
        HidError::PermissionDenied => ApiError::Refused {
            reason: super::NO_ACCESS,
        },
        HidError::Unplugged | HidError::NotTheListedInterface => ApiError::NotConnected,
        HidError::Os(_) | HidError::NotOnThisPlatform => ApiError::Refused {
            reason: "the system could not reach the Virtuoso XT receiver",
        },
    }
}

pub(super) struct Xt<'a> {
    pub(super) bus: &'a dyn HidBus,
    pub(super) dongle: &'a Dongle,
    pub(super) stop: &'a AtomicBool,
    pub(super) recovery: &'a Recovery,
    pub(super) wake: &'a mut WakeGuard,
}

impl Xt<'_> {
    fn open(&self) -> Result<Exchange<'_>, ApiError> {
        Exchange::open(self.bus, self.dongle, self.stop)
    }

    pub(super) fn read(&self, at: Timestamp) -> Result<VirtuosoState, ApiError> {
        let mut wire = self.open()?;
        // A failed read ends this series. Bragi does not label replies by property.
        let sidetone = wire.read(VirtuosoSetting::Sidetone)?;
        let power_off = wire.read(VirtuosoSetting::PowerOff)?;
        let brightness = wire.read(VirtuosoSetting::Brightness)?;
        Ok(VirtuosoState {
            sidetone: Some(sidetone),
            power_off: Some(power_off),
            brightness: Some(brightness),
            read_at: Some(at),
            recovery_pending: false,
        })
    }

    pub(super) fn restore(&mut self, explicit: bool) -> Result<(), ApiError> {
        if !self.recovery.pending()? {
            return if explicit && self.open()?.mode()? != 1 {
                Err(RECOVERY)
            } else {
                Ok(())
            };
        }
        self.wake.check()?;
        // The note is a presence marker. A failed quarantine cannot prevent a mode check.
        let _ = self.recovery.check_note();
        let mut wire = Exchange::open(self.bus, self.dongle, self.stop)?;
        match wire.mode()? {
            1 => {}
            2 => {
                wire.set(self.wake, Property::Mode, 1)?;
                if wire.mode()? != 1 {
                    return Err(RECOVERY);
                }
            }
            _ => return Err(RECOVERY),
        }
        self.recovery.clear()
    }

    pub(super) fn set(
        &mut self,
        setting: VirtuosoSetting,
        value: u8,
    ) -> Result<WriteOutcome, ApiError> {
        if !setting.allows(value) {
            return Err(ApiError::InvalidValue {
                what: "Virtuoso XT setting",
            });
        }
        self.wake.check()?;
        if self.recovery.pending()? {
            return Err(RECOVERY);
        }
        let mut wire = Exchange::open(self.bus, self.dongle, self.stop)?;
        if wire.mode()? != 1 {
            return Err(ApiError::ControlChannelBusy);
        }
        let previous = wire.read(setting)?;
        if previous == value {
            return Ok(WriteOutcome::Confirmed);
        }
        self.recovery.arm()?;
        let change = wire.set(self.wake, Property::Mode, 2).and_then(|()| {
            if wire.mode()? != 2 {
                return Err(NO_REPLY);
            }
            wire.change(self.wake, setting, value, previous)
        });
        drop(wire);
        // Open a fresh handle and require agreeing mode replies even after a failed SET.
        // This also attempts restoration when a one-shot CLI process is about to exit.
        self.restore(false).map_err(|_| RECOVERY)?;
        if change.is_err() {
            return Ok(WriteOutcome::NotConfirmed);
        }
        Ok(
            if self.open().and_then(|mut wire| wire.read(setting)) == Ok(value) {
                WriteOutcome::Confirmed
            } else {
                WriteOutcome::NotConfirmed
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use dc_transport::hid::RecordedHid;
    use std::fmt::Write as _;

    use super::*;

    // derived-upstream: Sapd/HeadsetControl 8b4b711, corsair_virtuoso_xt.hpp and
    // PR #570. The report format is observed; the transactions below are simulated.
    fn report(op: u8, status: u8, value: u32) -> String {
        let mut report = format!("in 01 01 {op:02x} {status:02x}");
        for byte in value.to_le_bytes() {
            write!(&mut report, " {byte:02x}").unwrap();
        }
        report.push_str(&" 00".repeat(56));
        report.push('\n');
        report
    }

    fn get(property: u8, value: u32) -> String {
        format!("out 02 09 02 {property:02x}\n{}", report(2, 0, value))
    }

    fn set(property: u8, value: u8, status: u8) -> String {
        format!(
            "out 02 09 01 {property:02x} 00 {value:02x} 00 00 00\n{}",
            report(1, status, 0)
        )
    }

    fn mode(value: u32) -> String {
        get(3, value).repeat(2)
    }

    fn on_xt(script: &str, test: impl FnOnce(Xt<'_>)) {
        let recording = RecordedHid::parse(&format!("dongle 1b1c 0a64\n{script}")).unwrap();
        let dongle = recording.dongles().unwrap().pop().unwrap();
        let dir = tempfile::tempdir().unwrap();
        let recovery = Recovery::lock(dir.path(), DeviceId::from_bytes([9; 16])).unwrap();
        test(Xt {
            bus: &recording,
            dongle: &dongle,
            stop: &AtomicBool::new(false),
            recovery: &recovery,
            wake: &mut WakeGuard::replay(),
        });
        assert!(recording.finished());
    }

    #[test]
    fn successful_setting_is_confirmed_only_after_restoring_hardware_mode() {
        let script = [
            mode(1),
            get(0x47, 720).repeat(2),
            set(3, 2, 0),
            mode(2),
            set(0x47, 0, 0),
            mode(2),
            set(3, 1, 0),
            mode(1),
            get(0x47, 0).repeat(2),
        ]
        .concat();
        on_xt(&script, |mut xt| {
            assert_eq!(
                xt.set(VirtuosoSetting::Sidetone, 0),
                Ok(WriteOutcome::Confirmed)
            );
            assert_eq!(xt.recovery.pending(), Ok(false));
        });
    }

    #[test]
    fn failed_setting_immediately_restores_without_resending_setting() {
        let script = [
            mode(1),
            get(0x47, 720).repeat(2),
            set(3, 2, 0),
            mode(2),
            set(0x47, 0, 9),
            mode(2),
            set(3, 1, 0),
            mode(1),
        ]
        .concat();
        on_xt(&script, |mut xt| {
            assert_eq!(
                xt.set(VirtuosoSetting::Sidetone, 0),
                Ok(WriteOutcome::NotConfirmed)
            );
            assert_eq!(xt.recovery.pending(), Ok(false));
        });
    }

    #[test]
    fn failed_restoration_keeps_the_recovery_note_for_a_later_retry() {
        let script = [
            mode(1),
            get(0x47, 720).repeat(2),
            set(3, 2, 0),
            mode(2),
            set(0x47, 0, 0),
            mode(2),
            set(3, 1, 9),
            mode(2),
            set(3, 1, 0),
            mode(1),
        ]
        .concat();
        on_xt(&script, |mut xt| {
            assert_eq!(xt.set(VirtuosoSetting::Sidetone, 0), Err(RECOVERY));
            assert_eq!(xt.recovery.pending(), Ok(true));
            assert_eq!(xt.restore(true), Ok(()));
            assert_eq!(xt.recovery.pending(), Ok(false));
        });
    }

    #[test]
    fn stale_hardware_mode_reply_cannot_clear_the_note() {
        let script = [
            format!("out 02 09 02 03\n{}{}", report(2, 0, 1), report(2, 0, 2)),
            get(3, 2),
        ]
        .concat();
        on_xt(&script, |mut xt| {
            xt.recovery.arm().unwrap();
            assert_eq!(xt.restore(true), Err(NO_REPLY));
            assert_eq!(xt.recovery.pending(), Ok(true));
        });
    }

    #[test]
    fn corrupt_note_is_quarantined_and_the_actual_headset_mode_is_checked() {
        on_xt(&mode(1), |mut xt| {
            fs::write(&xt.recovery.note, b"incomplete").unwrap();
            assert_eq!(xt.restore(true), Ok(()));
            assert_eq!(xt.recovery.pending(), Ok(false));
            assert_eq!(
                fs::read(xt.recovery.note.with_extension("quarantine")).unwrap(),
                b"incomplete"
            );
        });
    }
}
