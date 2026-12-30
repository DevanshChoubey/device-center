//! `DcRfcommDelegate` and `DcL2capDelegate`: the delegates of the two kinds of channel. Both keep
//! the same [`Ivars`] and act the same way; only the selectors IOBluetooth calls differ.
//!
//! IOBluetooth calls it on the main thread, not on `dc-iobluetooth` (observed: macOS 26,
//! device-center 0.1.10, Galaxy Buds Pro on the owner's Mac, 2026-12-07; hardware gate HW-M0 had
//! assumed the opposite). So every ivar is safe to use from any thread, the callbacks touch no
//! thread-local, and the work that needs the thread's channel registry (closing, forgetting) is
//! left in the thread's [`Inbox`] and done at its next turn. Bytes and the open's answer go
//! straight to their channels under a lock, so no frame is dropped or reordered.
//!
//! Every callback body runs in its own autorelease pool (M2b review m7): the run loop's pool only
//! drains between turns, and a link that streams data would otherwise grow it.

use crate::inbox::{ChannelNote, Inbox};
use crate::open_state::{OpenStep, open_complete};
use crate::sink::{Delivery, LinkSink};
use dc_core::steps::{LinkEnd, LinkNotes, LinkStep, SystemCall};
use objc2::rc::{Retained, autoreleasepool};
use objc2::runtime::NSObjectProtocol;
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::NSObject;
use objc2_io_bluetooth::{
    IOBluetoothL2CAPChannel, IOBluetoothL2CAPChannelDelegate, IOBluetoothRFCOMMChannel,
    IOBluetoothRFCOMMChannelDelegate,
};
use std::ffi::c_void;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use tokio::sync::oneshot;

/// A delegate's state, used from the main thread (callbacks) and `dc-iobluetooth` (sweeps).
pub(super) struct Ivars {
    /// Where bytes read from the device go.
    sink: Mutex<LinkSink>,
    /// The pending `open`'s answer; taken by the first callback that answers it.
    open_answer: Mutex<Option<oneshot::Sender<OpenStep>>>,
    /// The channel's key in the thread's channel registry.
    id: u64,
    /// Where the callbacks leave the work for `dc-iobluetooth`.
    inbox: Arc<Inbox>,
    /// Where the channel's steps are told.
    notes: LinkNotes,
}

// Callbacks arrive on another thread than the sweeps: no `RefCell` or `Cell` may come back here.
const _: () = {
    const fn shared_across_threads<T: Send + Sync>() {}
    shared_across_threads::<Ivars>();
};

/// A lock that a panic elsewhere cannot make unusable: the guarded values stay consistent.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
            autoreleasepool(|_| self.ivars().on_data(data, length));
        }

        #[unsafe(method(rfcommChannelOpenComplete:status:))]
        fn rfcomm_channel_open_complete(
            &self,
            _channel: Option<&IOBluetoothRFCOMMChannel>,
            status: i32,
        ) {
            autoreleasepool(|_| self.ivars().on_open_complete(status));
        }

        #[unsafe(method(rfcommChannelClosed:))]
        fn rfcomm_channel_closed(&self, _channel: Option<&IOBluetoothRFCOMMChannel>) {
            autoreleasepool(|_| self.ivars().on_closed());
        }
    }
);

define_class!(
    // SAFETY: the superclass `NSObject` has no subclassing requirements; the class does not
    // implement `Drop`, and its ivars are `'static`.
    #[unsafe(super(NSObject))]
    #[name = "DcL2capDelegate"]
    #[ivars = Ivars]
    pub(super) struct DcL2capDelegate;

    unsafe impl NSObjectProtocol for DcL2capDelegate {}

    unsafe impl IOBluetoothL2CAPChannelDelegate for DcL2capDelegate {
        #[unsafe(method(l2capChannelData:data:length:))]
        fn l2cap_channel_data(
            &self,
            _channel: Option<&IOBluetoothL2CAPChannel>,
            data: *mut c_void,
            length: usize,
        ) {
            autoreleasepool(|_| self.ivars().on_data(data, length));
        }

        #[unsafe(method(l2capChannelOpenComplete:status:))]
        fn l2cap_channel_open_complete(
            &self,
            _channel: Option<&IOBluetoothL2CAPChannel>,
            status: i32,
        ) {
            autoreleasepool(|_| self.ivars().on_open_complete(status));
        }

        #[unsafe(method(l2capChannelClosed:))]
        fn l2cap_channel_closed(&self, _channel: Option<&IOBluetoothL2CAPChannel>) {
            autoreleasepool(|_| self.ivars().on_closed());
        }
    }
);

/// The constructor and the host's two questions, the same for both delegates.
macro_rules! delegate_methods {
    ($class:ident) => {
        impl $class {
            /// Makes the delegate for channel `id`; `answer` receives the open's outcome and
            /// `inbox` the channel's end.
            pub(super) fn new(
                id: u64,
                sink: LinkSink,
                answer: oneshot::Sender<OpenStep>,
                inbox: Arc<Inbox>,
                notes: LinkNotes,
            ) -> Retained<Self> {
                let this = Self::alloc().set_ivars(Ivars::new(id, sink, answer, inbox, notes));
                // SAFETY: `init` on a freshly allocated object whose ivars are set, as
                // `define_class!` requires; `NSObject`'s `init` takes no arguments and returns
                // the same object.
                unsafe { msg_send![super(this), init] }
            }

            /// Ends the host's `rx`: drops the sink's sender (idempotent).
            pub(super) fn close_sink(&self) {
                self.ivars().close_sink();
            }

            /// Whether the host dropped its receiver, or the sink is already closed.
            pub(super) fn host_closed(&self) -> bool {
                self.ivars().host_closed()
            }
        }
    };
}

delegate_methods!(DcRfcommDelegate);
delegate_methods!(DcL2capDelegate);

impl Ivars {
    fn new(
        id: u64,
        sink: LinkSink,
        answer: oneshot::Sender<OpenStep>,
        inbox: Arc<Inbox>,
        notes: LinkNotes,
    ) -> Self {
        Self {
            sink: Mutex::new(sink),
            open_answer: Mutex::new(Some(answer)),
            id,
            inbox,
            notes,
        }
    }

    fn close_sink(&self) {
        lock(&self.sink).close();
    }

    fn host_closed(&self) -> bool {
        lock(&self.sink).host_closed()
    }

    /// Answers the pending open, once.
    fn answer(&self, step: OpenStep) {
        let pending = lock(&self.open_answer).take();
        if let Some(pending) = pending {
            // The `open` future may have given up; the close guard then tears the channel down.
            let _ = pending.send(step);
        }
    }

    /// The open ended: told with macOS's own code, which [`OpenStep`] groups.
    fn on_open_complete(&self, status: i32) {
        if status == 0 {
            self.notes.note(LinkStep::Opened);
        } else {
            self.notes.failed(SystemCall::Open, status.cast_unsigned());
        }
        self.answer(open_complete(status));
    }

    /// Delivers bytes read from the device, one chunk per callback (an L2CAP callback is one
    /// packet); a full or closed sink closes the channel.
    fn on_data(&self, data: *mut c_void, length: usize) {
        if data.is_null() || length == 0 {
            return;
        }
        // SAFETY: the delegate contract for `rfcommChannelData:data:length:` and
        // `l2capChannelData:data:length:` is a valid pointer to `length` bytes of received data
        // (derived-doc: objc2-io-bluetooth 0.3.2 `IOBluetoothRFCOMMChannel.rs` and
        // `IOBluetoothL2CAPChannel.rs`, the delegate protocols, read 2026-12-01 and 2026-12-30).
        // The binding does not say how long the buffer lives, so it is used only inside this
        // callback: `deliver` copies it before the callback returns. The null and zero-length
        // cases returned above.
        let bytes = unsafe { std::slice::from_raw_parts(data.cast::<u8>().cast_const(), length) };
        let delivery = lock(&self.sink).deliver(bytes);
        match delivery {
            Delivery::Delivered => {}
            Delivery::Overflow | Delivery::Closed => {
                if delivery == Delivery::Overflow {
                    self.notes.note(LinkStep::Ended(LinkEnd::TooFast));
                }
                // The sink closed itself (or the host dropped `rx`): the OS channel is closed at
                // the thread's next turn. The delegate is released on the main thread, after this
                // callback returned (review I1).
                self.inbox.channel(self.id, ChannelNote::Broken);
            }
        }
    }

    /// The device (or the system) closed the channel.
    fn on_closed(&self) {
        self.notes.note(LinkStep::Ended(LinkEnd::ByDevice));
        // A close before the open completed is `OpenStep::Closed`; after it, there is no pending
        // answer and this is a no-op.
        self.answer(OpenStep::Closed);
        // Recorded before the sink closes, so the thread forgets the channel rather than closing
        // it a second time when its sweep sees the closed sink.
        self.inbox.channel(self.id, ChannelNote::Closed);
        self.close_sink();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inbox::Pending;
    use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
    use tokio::sync::mpsc;

    /// Moves the delegate to the thread IOBluetooth calls it on (main, in the app).
    struct OnAnotherThread(Retained<DcRfcommDelegate>);
    // SAFETY: test only. Every ivar is `Send + Sync` (asserted above) and Objective-C reference
    // counting is atomic; sending the delegate to another thread is what IOBluetooth does.
    unsafe impl Send for OnAnotherThread {}

    #[test]
    #[allow(
        clippy::semicolon_if_nothing_returned,
        reason = "msg_send needs the unit return type spelled out"
    )]
    fn callbacks_on_another_thread_reach_the_host_and_the_inbox() {
        // observed: IOBluetooth calls the delegate on the main thread, not on dc-iobluetooth
        // (macOS 26, device-center 0.1.10, Galaxy Buds Pro on the owner's Mac, 2026-12-07).
        let woke = Arc::new(AtomicUsize::new(0));
        let w = Arc::clone(&woke);
        let inbox = Arc::new(Inbox::new(Arc::new(move || {
            w.fetch_add(1, SeqCst);
        })));
        let (to_host, mut rx) = mpsc::channel(4);
        let (sink, _ended) = LinkSink::new(to_host);
        let (answer, mut opened) = oneshot::channel();
        let delegate = OnAnotherThread(DcRfcommDelegate::new(
            7,
            sink,
            answer,
            Arc::clone(&inbox),
            LinkNotes::none(),
        ));
        std::thread::spawn(move || {
            let delegate = delegate;
            let d: &DcRfcommDelegate = &delegate.0;
            // SAFETY: the selector and argument types the class implements; nil channel, as
            // IOBluetooth may pass.
            let (): () = unsafe { msg_send![d, rfcommChannelOpenComplete: None::<&IOBluetoothRFCOMMChannel>, status: 0_i32] };
            let mut bytes = [0xfd_u8, 0x01, 0xdd];
            let data: *mut c_void = bytes.as_mut_ptr().cast();
            // SAFETY: as above; `data` points at `bytes.len()` live bytes for the whole call.
            let (): () = unsafe { msg_send![d, rfcommChannelData: None::<&IOBluetoothRFCOMMChannel>, data: data, length: bytes.len()] };
            // SAFETY: as above.
            let (): () = unsafe { msg_send![d, rfcommChannelClosed: None::<&IOBluetoothRFCOMMChannel>] };
        })
        .join()
        .unwrap();
        assert_eq!(opened.try_recv(), Ok(OpenStep::Opened));
        assert_eq!(rx.try_recv(), Ok(vec![0xfd, 0x01, 0xdd]));
        // The sink closed: the host sees the link end after the frame.
        assert_eq!(rx.try_recv(), Err(mpsc::error::TryRecvError::Disconnected));
        let mut want = Pending::default();
        want.channels.insert(7, ChannelNote::Closed);
        assert_eq!(inbox.take(), want);
        assert_eq!(woke.load(SeqCst), 1);
    }

    #[test]
    #[allow(
        clippy::semicolon_if_nothing_returned,
        reason = "msg_send needs the unit return type spelled out"
    )]
    fn each_l2cap_callback_is_one_packet() {
        // dc-transport's `Link`: one packet per chunk each way.
        let inbox = Arc::new(Inbox::new(Arc::new(|| {})));
        let (to_host, mut rx) = mpsc::channel(4);
        let (sink, _ended) = LinkSink::new(to_host);
        let (answer, mut opened) = oneshot::channel();
        let delegate = DcL2capDelegate::new(8, sink, answer, inbox, LinkNotes::none());
        // SAFETY: the selector and argument types the class implements; nil channel.
        let (): () = unsafe {
            msg_send![&*delegate, l2capChannelOpenComplete: None::<&IOBluetoothL2CAPChannel>, status: 0_i32]
        };
        for mut packet in [[1_u8, 2], [3, 4]] {
            let data: *mut c_void = packet.as_mut_ptr().cast();
            // SAFETY: as above; `data` points at 2 live bytes for the whole call.
            let (): () = unsafe {
                msg_send![&*delegate, l2capChannelData: None::<&IOBluetoothL2CAPChannel>, data: data, length: 2_usize]
            };
        }
        assert_eq!(opened.try_recv(), Ok(OpenStep::Opened));
        assert_eq!(rx.try_recv(), Ok(vec![1, 2]));
        assert_eq!(rx.try_recv(), Ok(vec![3, 4]));
    }
}
