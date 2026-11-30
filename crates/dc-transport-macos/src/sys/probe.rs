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
        fn open_complete(&self, channel: Option<&IOBluetoothRFCOMMChannel>, _status: i32) {
            report("open-complete", self.ivars());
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

/// Runs on the run-loop thread: registers the observer and opens each device's channel.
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
    KEEP.with_borrow_mut(|keep| {
        keep.push(Retained::into_super(Retained::into_super(observer)));
        if let Some(note) = note {
            let note: Retained<IOBluetoothUserNotification> = note;
            keep.push(Retained::into_super(Retained::into_super(note)));
        }
    });
    // SAFETY: class method with no arguments.
    let Some(paired) = (unsafe { IOBluetoothDevice::pairedDevices() }) else {
        return;
    };
    for object in &paired {
        let Some(device) = object.downcast_ref::<IOBluetoothDevice>() else {
            continue;
        };
        // SAFETY: plain property read.
        if !unsafe { device.isConnected() } {
            continue;
        }
        let Some(channel_id) = sony_channel(device) else {
            continue;
        };
        let hash = short_hash(device);
        let delegate = Delegate::alloc().set_ivars(hash);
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
        eprintln!("open requested status={status}");
        KEEP.with_borrow_mut(|keep| {
            keep.push(Retained::into_super(Retained::into_super(delegate)));
        });
    }
}

/// Runs the probe for `seconds`, printing one line per IOBluetooth callback.
pub fn probe(host: RunLoopHost, seconds: u64) {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread().build() else {
        eprintln!("runloop_probe: could not start the async runtime");
        return;
    };
    let Ok((bridge, handle)) = runtime.block_on(spawn(host)) else {
        eprintln!("runloop_probe: the run-loop thread did not start");
        return;
    };
    let job: Job = Box::new(setup);
    if bridge.send(job).is_err() {
        eprintln!("runloop_probe: could not queue the setup job");
    }
    std::thread::sleep(Duration::from_secs(seconds));
    drop(bridge);
    let _ = handle.join();
}
