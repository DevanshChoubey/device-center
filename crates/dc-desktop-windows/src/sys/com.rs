//! COM set up for the calling thread, for as long as a guard lives; and the guards that free
//! what COM hands out.

use std::ffi::c_void;
use std::marker::PhantomData;

use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};

use crate::AudioError;

/// COM, initialised on this thread while it lives. Not `Send`: it must be dropped on the thread
/// that made it.
pub(super) struct Com {
    /// Whether this guard's `CoInitializeEx` succeeded, so it owes a `CoUninitialize`.
    owes_uninit: bool,
    _thread_bound: PhantomData<*const ()>,
}

impl Com {
    /// Joins the multithreaded apartment. A thread already in a single-threaded one is used as
    /// it is (Core Audio works in either), and nothing is torn down for it.
    pub(super) fn init() -> Result<Self, AudioError> {
        // SAFETY: the reserved pointer is None, as required; the matching `CoUninitialize` is
        // made by `Drop` on this same thread (the guard is not `Send`).
        let hr = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        if hr.is_ok() {
            Ok(Self {
                owes_uninit: true,
                _thread_bound: PhantomData,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                owes_uninit: false,
                _thread_bound: PhantomData,
            })
        } else {
            Err(AudioError::new("CoInitializeEx", hr.0.cast_unsigned()))
        }
    }
}

impl Drop for Com {
    fn drop(&mut self) {
        if self.owes_uninit {
            // SAFETY: pairs the successful `CoInitializeEx` of `init` on this thread; every COM
            // object made under the guard was a local of a call that has returned.
            unsafe { CoUninitialize() };
        }
    }
}

/// Memory COM allocated with `CoTaskMemAlloc`, freed when this drops.
pub(super) struct TaskMem(pub(super) *const c_void);

impl Drop for TaskMem {
    fn drop(&mut self) {
        // SAFETY: the pointer came from a COM call that hands its result to the caller to free
        // with `CoTaskMemFree`, and this guard frees it once.
        unsafe { CoTaskMemFree(Some(self.0)) };
    }
}

/// A `PROPVARIANT` a call filled, cleared when this drops.
pub(super) struct PropVariant(pub(super) PROPVARIANT);

impl Drop for PropVariant {
    fn drop(&mut self) {
        // SAFETY: the value was initialised by the call that returned it and is cleared once;
        // a failure leaves nothing to free.
        let _ignored = unsafe { PropVariantClear(&raw mut self.0) };
    }
}
