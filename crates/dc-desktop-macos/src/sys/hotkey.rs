//! The Carbon hot key calls (`HIToolbox` `CarbonEvents.h`): an event handler on the application
//! target for `kEventHotKeyPressed`, and `RegisterEventHotKey` per key. The main thread's run
//! loop dispatches the events, so every call here is made on the main thread; the types are not
//! `Send`.

use std::ffi::c_void;
use std::panic::{AssertUnwindSafe, catch_unwind};

use crate::AudioError;
use crate::hotkey::OnPress;

/// `EventTypeSpec`.
#[repr(C)]
struct EventTypeSpec {
    event_class: u32,
    event_kind: u32,
}

/// `EventHotKeyID`.
#[repr(C)]
#[derive(Clone, Copy)]
struct EventHotKeyId {
    signature: u32,
    id: u32,
}

/// `EventHandlerProcPtr`.
type EventHandlerProc = extern "C" fn(*mut c_void, *mut c_void, *mut c_void) -> i32;

#[link(name = "Carbon", kind = "framework")]
unsafe extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: EventHandlerProc,
        type_count: usize,
        types: *const EventTypeSpec,
        user_data: *mut c_void,
        out_ref: *mut *mut c_void,
    ) -> i32;
    fn RemoveEventHandler(handler: *mut c_void) -> i32;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        id: EventHotKeyId,
        target: *mut c_void,
        options: u32,
        out_ref: *mut *mut c_void,
    ) -> i32;
    fn UnregisterEventHotKey(hot_key: *mut c_void) -> i32;
    fn GetEventParameter(
        event: *mut c_void,
        name: u32,
        desired_type: u32,
        actual_type: *mut u32,
        buffer_size: usize,
        actual_size: *mut usize,
        data: *mut c_void,
    ) -> i32;
}

/// `kEventClassKeyboard`.
const KEYBOARD: u32 = crate::fourcc(b"keyb");
/// `kEventHotKeyPressed`.
const HOT_KEY_PRESSED: u32 = 5;
/// `kEventParamDirectObject`.
const DIRECT_OBJECT: u32 = crate::fourcc(b"----");
/// `typeEventHotKeyID`.
const HOT_KEY_ID: u32 = crate::fourcc(b"hkid");
/// This app's hot keys carry this signature, so another handler's are left alone.
const SIGNATURE: u32 = crate::fourcc(b"dcdc");
/// `eventNotHandledErr`: the event goes on to the next handler.
const NOT_HANDLED: i32 = -9874;

/// The handler that reports presses, removed when this drops.
pub(crate) struct Handler {
    handler: *mut c_void,
    /// What `handler` was given as its user data: owned here, freed after the removal.
    on_press: *mut OnPress,
}

extern "C" fn pressed(_call: *mut c_void, event: *mut c_void, user_data: *mut c_void) -> i32 {
    let mut id = EventHotKeyId {
        signature: 0,
        id: 0,
    };
    // SAFETY: `event` is the event Carbon is dispatching to this handler; `id` is a writable
    // EventHotKeyID of exactly the size given.
    let status = unsafe {
        GetEventParameter(
            event,
            DIRECT_OBJECT,
            HOT_KEY_ID,
            std::ptr::null_mut(),
            size_of::<EventHotKeyId>(),
            std::ptr::null_mut(),
            (&raw mut id).cast::<c_void>(),
        )
    };
    if status != 0 || id.signature != SIGNATURE || user_data.is_null() {
        return NOT_HANDLED;
    }
    // SAFETY: `user_data` is the `OnPress` box `install` leaked for this handler, freed only
    // after the handler is removed, and only read here, on the main thread.
    let on_press = unsafe { &*user_data.cast::<OnPress>() };
    // A panic must not cross into Carbon.
    let _ignored = catch_unwind(AssertUnwindSafe(|| on_press(id.id)));
    0
}

/// Installs the handler on the application target; each press of this app's hot keys goes to
/// `on_press` with its number.
pub(crate) fn install(on_press: OnPress) -> Result<Handler, AudioError> {
    let on_press = Box::into_raw(Box::new(on_press));
    let types = [EventTypeSpec {
        event_class: KEYBOARD,
        event_kind: HOT_KEY_PRESSED,
    }];
    let mut handler = std::ptr::null_mut();
    // SAFETY: no arguments; the application target lives as long as the app.
    let target = unsafe { GetApplicationEventTarget() };
    // SAFETY: `types` holds one spec and outlives the call; `on_press` stays valid until the
    // handler is removed (`Handler::drop`); `handler` is a writable pointer.
    let status = unsafe {
        InstallEventHandler(
            target,
            pressed,
            types.len(),
            types.as_ptr(),
            on_press.cast::<c_void>(),
            &raw mut handler,
        )
    };
    if status != 0 {
        // SAFETY: the handler was not installed, so nothing else holds the box.
        drop(unsafe { Box::from_raw(on_press) });
        return Err(AudioError::new("InstallEventHandler", status));
    }
    Ok(Handler { handler, on_press })
}

impl Drop for Handler {
    fn drop(&mut self) {
        // SAFETY: the handler was installed by `install` and is removed once.
        let _ignored = unsafe { RemoveEventHandler(self.handler) };
        // SAFETY: the handler that read the box is removed, so this is its only owner.
        drop(unsafe { Box::from_raw(self.on_press) });
    }
}

/// One registered hot key, taken away when this drops.
pub(crate) struct HotKey(*mut c_void);

/// Registers `key_code` with `modifiers` under `number`.
pub(crate) fn register(number: u32, key_code: u32, modifiers: u32) -> Result<HotKey, AudioError> {
    let mut hot_key = std::ptr::null_mut();
    let id = EventHotKeyId {
        signature: SIGNATURE,
        id: number,
    };
    // SAFETY: no arguments; the application target lives as long as the app.
    let target = unsafe { GetApplicationEventTarget() };
    // SAFETY: plain values and a writable pointer that outlives the call.
    let status =
        unsafe { RegisterEventHotKey(key_code, modifiers, id, target, 0, &raw mut hot_key) };
    if status != 0 || hot_key.is_null() {
        return Err(AudioError::new("RegisterEventHotKey", status));
    }
    Ok(HotKey(hot_key))
}

impl Drop for HotKey {
    fn drop(&mut self) {
        // SAFETY: the hot key was registered by `register` and is taken away once.
        let _ignored = unsafe { UnregisterEventHotKey(self.0) };
    }
}
