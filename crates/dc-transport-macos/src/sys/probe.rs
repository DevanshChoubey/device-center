//! Hardware gate HW-M0: do IOBluetooth callbacks arrive on our own run-loop thread?
//!
//! `probe` runs the `dc-iobluetooth` thread, registers for connect notifications and opens (then
//! at once closes) the Sony v1 RFCOMM channel of every paired, connected device. Each callback
//! prints `callback=<open-complete|connect> thread=<name> main=<bool> dev=<4 hex>`; the device is
//! shown only by a short hash, never its address or name.
#![expect(
    clippy::print_stdout,
    clippy::print_stderr,
    reason = "the probe's output is its product"
)]

use super::runloop::{Job, spawn};
use crate::host::RunLoopHost;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject};
use objc2::{AnyThread, DefinedClass, define_class, msg_send, sel};
use objc2_core_foundation::{
    CFRetained, CFRunLoop, CFRunLoopSource, CFRunLoopSourceContext, kCFRunLoopDefaultMode,
};
use objc2_foundation::NSThread;
use objc2_io_bluetooth::{
    IOBluetoothDevice, IOBluetoothRFCOMMChannel, IOBluetoothSDPUUID, IOBluetoothUserNotification,
};
use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::ffi::c_void;
use std::hash::{Hash, Hasher};
use std::time::Duration;

/// The Sony v1 service UUID, 96cc203e-5068-46ad-b32d-e316f5e069ba.
/// derived-upstream: BudsLink `sonyDevice.js` at c7d169b.
const SONY_V1: [u8; 16] = [
    0x96, 0xcc, 0x20, 0x3e, 0x50, 0x68, 0x46, 0xad, 0xb3, 0x2d, 0xe3, 0x16, 0xf5, 0xe0, 0x69, 0xba,
];

thread_local! {
    /// Keeps the observer, delegates and notification alive on the run-loop thread.
    static KEEP: RefCell<Vec<Retained<AnyObject>>> = const { RefCell::new(Vec::new()) };
}

/// Four hex digits identifying a device without revealing its address.
fn short_hash(device: &IOBluetoothDevice) -> String {
    // SAFETY: plain property read on a live device object.
    let address = unsafe { device.addressString() }.map(|s| s.to_string());
    let mut hasher = DefaultHasher::new();
    address.hash(&mut hasher);
    format!("{:04x}", hasher.finish() & 0xFFFF)
}

fn report(callback: &str, device: &str) {
    let thread = std::thread::current();
    let main = NSThread::isMainThread_class();
    println!(
        "callback={callback} thread={} main={main} dev={device}",
        thread.name().unwrap_or("unnamed")
    );
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the class has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "DcProbeObserver"]
    struct Observer;

    impl Observer {
        #[unsafe(method(deviceConnected:device:))]
        fn device_connected(&self, _note: &AnyObject, device: &IOBluetoothDevice) {
            report("connect", &short_hash(device));
        }
    }
);

define_class!(
    // SAFETY: NSObject has no subclassing requirements and the class has no `Drop`.
    #[unsafe(super(NSObject))]
    #[name = "DcProbeDelegate"]
    #[ivars = String]
    struct Delegate;

    impl Delegate {
        #[unsafe(method(rfcommChannelOpenComplete:status:))]
        fn open_complete(&self, channel: Option<&IOBluetoothRFCOMMChannel>, status: i32) {
            report(
                &format!("open-complete status=0x{:08x}", status.cast_unsigned()),
                self.ivars(),
            );
            if let Some(channel) = channel {
                // SAFETY: the channel is live for the duration of its own callback.
                let _ = unsafe { channel.closeChannel() };
            }
        }
    }
);

/// The Sony v1 RFCOMM channel id of `device`, if its service record has one.
fn sony_channel(device: &IOBluetoothDevice) -> Option<u8> {
    // SAFETY: SONY_V1 is 16 readable bytes and the length says so.
    let uuid =
        unsafe { IOBluetoothSDPUUID::uuidWithBytes_length(SONY_V1.as_ptr().cast::<c_void>(), 16) }?;
    // SAFETY: `uuid` is a live object.
    let record = unsafe { device.getServiceRecordForUUID(Some(&uuid)) }?;
    let mut id: u8 = 0;
    // SAFETY: `&mut id` is a valid pointer to one `BluetoothRFCOMMChannelID` (u8).
    let status = unsafe { record.getRFCOMMChannelID(&raw mut id) };
    (status == 0).then_some(id)
}

thread_local! {
    /// The connect notification, unregistered by `teardown` before the observer is released.
    static NOTE: RefCell<Option<Retained<IOBluetoothUserNotification>>> = const { RefCell::new(None) };
}

/// Opens the Sony v1 channel of one connected device; true when IOBluetooth accepted the request.
fn open_sony(device: &IOBluetoothDevice, channel_id: u8) -> bool {
    let hash = short_hash(device);
    let delegate = Delegate::alloc().set_ivars(hash.clone());
    // SAFETY: `init` on a freshly allocated NSObject subclass.
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    let mut channel: Option<Retained<IOBluetoothRFCOMMChannel>> = None;
    // SAFETY: `channel` is a valid out-pointer slot and the delegate implements
    // `rfcommChannelOpenComplete:status:`.
    let status = unsafe {
        device.openRFCOMMChannelAsync_withChannelID_delegate(
            Some(&mut channel),
            channel_id,
            Some(&delegate),
        )
    };
    eprintln!(
        "open requested dev={hash} status=0x{:08x}",
        status.cast_unsigned()
    );
    // The delegate and the channel stay alive until the probe ends: whether IOBluetooth alone
    // keeps the channel until open-complete is `pending`, and a dropped channel would look like
    // "no callback".
    KEEP.with_borrow_mut(|keep| {
        keep.push(Retained::into_super(Retained::into_super(delegate)));
        if let Some(channel) = channel {
            keep.push(Retained::into_super(Retained::into_super(
                Retained::into_super(channel),
            )));
        }
    });
    status == 0
}

/// Runs on the run-loop thread: registers the observer and opens each device's channel, then
/// prints one summary line.
fn setup() {
    let this = Observer::alloc().set_ivars(());
    // SAFETY: `init` on a freshly allocated NSObject subclass.
    let observer: Retained<Observer> = unsafe { msg_send![super(this), init] };
    // SAFETY: the observer implements `deviceConnected:device:` with the two arguments
    // IOBluetooth documents for connect notifications.
    let note = unsafe {
        IOBluetoothDevice::registerForConnectNotifications_selector(
            Some(&observer),
            Some(sel!(deviceConnected:device:)),
        )
    };
    NOTE.with_borrow_mut(|slot| *slot = note);
    KEEP.with_borrow_mut(|keep| keep.push(Retained::into_super(Retained::into_super(observer))));
    // SAFETY: class method with no arguments.
    let paired = unsafe { IOBluetoothDevice::pairedDevices() };
    let (mut devices, mut connected, mut sony, mut opened) = (0_u32, 0_u32, 0_u32, 0_u32);
    for object in paired.iter().flat_map(|array| array.iter()) {
        let Some(device) = object.downcast_ref::<IOBluetoothDevice>() else {
            continue;
        };
        devices = devices.saturating_add(1);
        // SAFETY: plain property read.
        if !unsafe { device.isConnected() } {
            continue;
        }
        connected = connected.saturating_add(1);
        let Some(channel_id) = sony_channel(device) else {
            continue;
        };
        sony = sony.saturating_add(1);
        if open_sony(device, channel_id) {
            opened = opened.saturating_add(1);
        }
    }
    println!("summary devices={devices} connected={connected} sony-v1={sony} opened={opened}");
}

/// Unregisters the connect notification before the observer is released.
fn teardown() {
    NOTE.with_borrow_mut(|slot| {
        if let Some(note) = slot.take() {
            // SAFETY: the notification is live and unregistered once.
            unsafe { note.unregister() };
        }
    });
}

/// A main-run-loop handle that another thread may stop.
struct MainLoop(CFRetained<CFRunLoop>);

// SAFETY: only `stop` is called from the other thread, and Apple documents the Core Foundation
// run-loop functions as thread-safe: derived-doc
// https://developer.apple.com/library/archive/documentation/Cocoa/Conceptual/Multithreading/RunLoopManagement/RunLoopManagement.html
// (read 2026-11-30), "Thread Safety and Run Loop Objects".
unsafe impl Send for MainLoop {}

impl MainLoop {
    fn stop(&self) {
        self.0.stop();
    }
}

extern "C-unwind" fn keep_alive(_info: *mut c_void) {}

/// Runs the calling (main) thread's run loop for `seconds`, so a callback delivered to the main
/// thread is observed as `main=true`. A run loop without sources returns at once, so a no-op
/// source keeps it running.
fn run_main_loop(seconds: u64) {
    let Some(run_loop) = CFRunLoop::current() else {
        std::thread::sleep(Duration::from_secs(seconds));
        return;
    };
    let mut context = CFRunLoopSourceContext {
        version: 0,
        info: std::ptr::null_mut(),
        retain: None,
        release: None,
        copyDescription: None,
        equal: None,
        hash: None,
        schedule: None,
        cancel: None,
        perform: Some(keep_alive),
    };
    // SAFETY: a null allocator selects the default one; `context` is a valid, initialised struct
    // that CFRunLoopSourceCreate copies.
    let source = unsafe { CFRunLoopSource::new(None, 0, &raw mut context) };
    // SAFETY: reading the extern static `kCFRunLoopDefaultMode`, always initialised.
    let mode = unsafe { kCFRunLoopDefaultMode };
    run_loop.add_source(source.as_deref(), mode);
    let stopper = MainLoop(run_loop);
    let timer = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_secs(seconds));
        stopper.stop();
    });
    CFRunLoop::run();
    let _ = timer.join();
}

/// Runs the probe for `seconds`, printing one line per IOBluetooth callback. The main thread
/// runs its own run loop meanwhile, so delivery on the main thread is observable.
pub fn probe(host: RunLoopHost, seconds: u64) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() else {
        eprintln!("runloop_probe: could not start the async runtime");
        return;
    };
    let Ok((bridge, handle)) = runtime.block_on(spawn(host)) else {
        eprintln!("runloop_probe: the run-loop thread did not start");
        return;
    };
    let setup_job: Job = Box::new(setup);
    if bridge.send(setup_job).is_err() {
        eprintln!("runloop_probe: could not queue the setup job");
    }
    run_main_loop(seconds);
    let teardown_job: Job = Box::new(teardown);
    let _ = bridge.send(teardown_job);
    drop(bridge);
    let _ = handle.join();
}
