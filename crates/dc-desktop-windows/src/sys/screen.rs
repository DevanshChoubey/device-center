//! `PowerSettingRegisterNotification`, for [`crate::screen`].

use std::ffi::c_void;
use std::sync::atomic::{AtomicU8, Ordering};

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, HPOWERNOTIFY, POWERBROADCAST_SETTING,
    PowerSettingRegisterNotification, PowerSettingUnregisterNotification,
};
use windows::Win32::System::SystemServices::GUID_CONSOLE_DISPLAY_STATE;
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE};

use crate::screen::{NOT_SAID, is_off};

/// What Windows said last. One for the program: the screen is, too, and nothing has to outlive a watch.
static STATE: AtomicU8 = AtomicU8::new(NOT_SAID);

unsafe extern "system" fn told(_context: *const c_void, kind: u32, setting: *const c_void) -> u32 {
    if kind == PBT_POWERSETTINGCHANGE && !setting.is_null() {
        // SAFETY: for this kind Windows hands a live POWERBROADCAST_SETTING, for the time of this call.
        let setting = unsafe { &*setting.cast::<POWERBROADCAST_SETTING>() };
        if setting.PowerSetting == GUID_CONSOLE_DISPLAY_STATE {
            // The state is a small number, and its lowest byte comes first.
            let [state] = setting.Data;
            STATE.store(state, Ordering::Relaxed);
        }
    }
    ERROR_SUCCESS.0
}

/// Windows tells of the screen until this is dropped.
pub struct Watch(HPOWERNOTIFY);

impl Watch {
    /// Starts it. Windows says how it is now at once. `None` when it does not take it.
    #[must_use]
    pub fn start() -> Option<Self> {
        let mut parameters = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS {
            Callback: Some(told),
            Context: std::ptr::null_mut(),
        };
        let recipient = HANDLE((&raw mut parameters).cast());
        let which = GUID_CONSOLE_DISPLAY_STATE;
        let mut handle = std::ptr::null_mut();
        // SAFETY: the setting and the parameters live until this returns, which copies them; `told` is a function of the program and
        // uses no context; the handle is written to a local.
        let answer = unsafe {
            PowerSettingRegisterNotification(
                &raw const which,
                DEVICE_NOTIFY_CALLBACK,
                recipient,
                &raw mut handle,
            )
        };
        (answer == ERROR_SUCCESS).then(|| Self(HPOWERNOTIFY(handle as isize)))
    }

    /// Whether the screen is off. While Windows has not said it, it is not.
    #[must_use]
    pub fn is_off(&self) -> bool {
        is_off(STATE.load(Ordering::Relaxed))
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        // SAFETY: the handle of `start`, given back once.
        let _answer = unsafe { PowerSettingUnregisterNotification(self.0) };
    }
}
