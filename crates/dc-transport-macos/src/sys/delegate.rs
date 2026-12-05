//! `DcRfcommDelegate`: the RFCOMM channel's delegate. It runs on the `dc-iobluetooth` thread, so
//! it is a plain `NSObject` subclass, not `MainThreadOnly`.
//!
//! Every callback body runs in its own autorelease pool (M2b review m7): the run loop's pool only
//! drains between turns, and a link that streams data would otherwise grow it.

use super::open::{forget_closed, teardown};
use crate::open_state::{OpenStep, open_complete};
use crate::sink::{Delivery, LinkSink};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::NSObjectProtocol;
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::NSObject;
use objc2_io_bluetooth::{IOBluetoothRFCOMMChannel, IOBluetoothRFCOMMChannelDelegate};
use std::cell::RefCell;
use std::ffi::c_void;
use tokio::sync::oneshot;

/// The delegate's state. Only the run-loop thread touches it.
pub(super) struct Ivars {
    /// Where bytes read from the device go.
    sink: RefCell<LinkSink>,
    /// The pending `open`'s answer; taken by the first callback that answers it.
    open_answer: RefCell<Option<oneshot::Sender<OpenStep>>>,
    /// The channel's key in the thread's channel registry.
    id: u64,
}

define_class!(
    // SAFETY: the superclass `NSObject` has no subclassing requirements; the class does not
    // implement `Drop`, and its ivars are `'static`.
    #[unsafe(super(NSObject))]
    #[name = "DcRfcommDelegate"]
    #[ivars = Ivars]
    pub(super) struct DcRfcommDelegate;

    unsafe impl NSObjectProtocol for DcRfcommDelegate {}

    unsafe impl IOBluetoothRFCOMMChannelDelegate for DcRfcommDelegate {
        #[unsafe(method(rfcommChannelData:data:length:))]
        fn rfcomm_channel_data(
            &self,
            _channel: Option<&IOBluetoothRFCOMMChannel>,
            data: *mut c_void,
            length: usize,
        ) {
            autoreleasepool(|_| self.on_data(data, length));
        }

        #[unsafe(method(rfcommChannelOpenComplete:status:))]
        fn rfcomm_channel_open_complete(
            &self,
            _channel: Option<&IOBluetoothRFCOMMChannel>,
            status: i32,
        ) {
            autoreleasepool(|_| self.answer(open_complete(status)));
        }

        #[unsafe(method(rfcommChannelClosed:))]
        fn rfcomm_channel_closed(&self, _channel: Option<&IOBluetoothRFCOMMChannel>) {
            autoreleasepool(|_| self.on_closed());
        }
    }
);

impl DcRfcommDelegate {
    /// Makes the delegate for channel `id`; `answer` receives the open's outcome.
    pub(super) fn new(
        id: u64,
        sink: LinkSink,
        answer: oneshot::Sender<OpenStep>,
    ) -> Retained<Self> {
        let this = Self::alloc().set_ivars(Ivars {
            sink: RefCell::new(sink),
            open_answer: RefCell::new(Some(answer)),
            id,
        });
        // SAFETY: `init` on a freshly allocated object whose ivars are set, as `define_class!`
        // requires; `NSObject`'s `init` takes no arguments and returns the same object.
        unsafe { msg_send![super(this), init] }
    }

    /// Ends the host's `rx`: drops the sink's sender (idempotent).
    pub(super) fn close_sink(&self) {
        // A re-entrant borrow cannot happen on one thread outside `on_data`, which releases its
        // borrow before it can reach here; if it did, the sink would already be closing.
        if let Ok(mut sink) = self.ivars().sink.try_borrow_mut() {
            sink.close();
        }
    }

    /// Whether the host dropped its receiver, or the sink is already closed.
    pub(super) fn host_closed(&self) -> bool {
        self.ivars()
            .sink
            .try_borrow()
            .is_ok_and(|sink| sink.host_closed())
    }

    /// Answers the pending open, once.
    fn answer(&self, step: OpenStep) {
        let pending = self
            .ivars()
            .open_answer
            .try_borrow_mut()
            .ok()
            .and_then(|mut slot| slot.take());
        if let Some(pending) = pending {
            // The `open` future may have given up; the close guard then tears the channel down.
            let _ = pending.send(step);
        }
    }

    /// Delivers bytes read from the device; a full or closed sink closes the channel.
    fn on_data(&self, data: *mut c_void, length: usize) {
        if data.is_null() || length == 0 {
            return;
        }
        // SAFETY: the delegate contract for `rfcommChannelData:data:length:` is a valid pointer to
        // `length` bytes of received data (derived-doc: objc2-io-bluetooth 0.3.2
        // `IOBluetoothRFCOMMChannel.rs`, protocol `IOBluetoothRFCOMMChannelDelegate`, read
        // 2026-12-01). The binding does not say how long the buffer lives, so it is used only
        // inside this callback: `deliver` copies it before the callback returns. The null and
        // zero-length cases returned above.
        let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>().cast_const(), length) };
        let Ok(mut sink) = self.ivars().sink.try_borrow_mut() else {
            tracing::debug!("RFCOMM data arrived while the sink was borrowed; dropped");
            return;
        };
        let delivery = sink.deliver(bytes);
        drop(sink);
        match delivery {
            Delivery::Delivered => {}
            Delivery::Overflow | Delivery::Closed => {
                // The sink closed itself (or the host dropped `rx`): close the OS channel too.
                // The delegate is retired, not freed, so it outlives this callback (review I1).
                teardown(self.ivars().id);
            }
        }
    }

    /// The device (or the system) closed the channel.
    fn on_closed(&self) {
        // A close before the open completed is `OpenStep::Closed`; after it, there is no pending
        // answer and this is a no-op.
        self.answer(OpenStep::Closed);
        forget_closed(self.ivars().id);
    }
}
