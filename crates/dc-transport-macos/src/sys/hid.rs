//! USB HID devices: finding them in the IO registry, and exchanging reports with an open one.
//!
//! Listing reads the registry and touches no device; it needs no permission. A device is opened shared, never
//! seized, and only when `hid_rule::may_open` says that macOS will ask nothing.
//!
//! Each open device has a thread of its own, `dc-hid`, which makes every call to it: they block, and input reports
//! arrive on the run loop that the device is scheduled on. The thread runs that loop only while it is asked for
//! reports, so the callback runs inside those calls and nowhere else. A caller never waits longer than
//! [`HID_CALL_TIMEOUT`] beyond its own limit; after that the link is of no use any more.

use crate::hid_rule::{
    HID_CALL_TIMEOUT, HID_REPORT_MAX, HidFailure, HidUse, InputAccess, RawHid, WaitingReports,
    hid_failure, may_open, needs_input_monitoring, outgoing, overwrite,
};
use objc2::rc::autoreleasepool;
use objc2_core_foundation::{
    CFArray, CFBoolean, CFData, CFDictionary, CFIndex, CFNumber, CFRetained, CFRunLoop,
    CFRunLoopRunResult, CFString, CFType, kCFRunLoopDefaultMode,
};
use objc2_io_kit::{
    IOHIDAccessType, IOHIDCheckAccess, IOHIDDevice, IOHIDReportType, IOHIDRequestAccess,
    IOHIDRequestType, IOIteratorNext, IOObjectRelease, IORegistryEntryCreateCFProperty,
    IORegistryEntryGetParentEntry, IORegistryEntryGetRegistryEntryID, IORegistryEntryIDMatching,
    IOReturn, IOServiceGetMatchingService, IOServiceGetMatchingServices, IOServiceMatching,
    io_object_t, kIOHIDOptionsTypeNone,
};
use std::cell::RefCell;
use std::ffi::{CStr, c_char, c_void};
use std::ptr::NonNull;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::time::{Duration, Instant};

/// The default main port. The constant for it, `kIOMainPortDefault`, is not there before macOS 12; Apple documents
/// that 0 means the same.
const MAIN_PORT: u32 = 0;
/// How far above a HID device its USB interface may be. The hub it is plugged into has interfaces too, further up.
const PARENTS: usize = 3;
/// How long closing may keep whoever drops a link.
const CLOSING: Duration = Duration::from_millis(500);
/// The pause when the run loop has nothing to wait for, so that it does not spin.
const IDLE: Duration = Duration::from_millis(10);
/// How often old reports are looked for before a question.
const ROUNDS: usize = 64;

/// A reference to a registry entry or an iterator over them.
struct Entry(io_object_t);

impl Entry {
    /// `None` for the null object.
    fn new(object: io_object_t) -> Option<Self> {
        (object != 0).then_some(Self(object))
    }

    /// The registered device with this registry id.
    fn find(id: u64) -> Option<Self> {
        // SAFETY: takes a number; the dictionary it returns goes only to the matching call below.
        let matching = unsafe { IORegistryEntryIDMatching(id) }?;
        // SAFETY: a `CFMutableDictionary` is a `CFDictionary`; its content is not looked at here.
        let matching = unsafe { CFRetained::cast_unchecked::<CFDictionary>(matching) };
        // SAFETY: `MAIN_PORT` is the default port; the dictionary is a matching dictionary of IOKit's own, and the
        // binding hands over the reference that the call consumes. The caller owns the result, as `Entry` does.
        Self::new(unsafe { IOServiceGetMatchingService(MAIN_PORT, Some(matching)) })
    }

    /// Its registry id.
    fn id(&self) -> Option<u64> {
        let mut id = 0;
        // SAFETY: `self.0` is a live object, and `id` is valid for the write.
        let result = unsafe { IORegistryEntryGetRegistryEntryID(self.0, &raw mut id) };
        (result == 0).then_some(id)
    }

    /// The entry above it in the service plane.
    fn parent(&self) -> Option<Self> {
        // An `io_name_t` is 128 characters; `IOService`, as C has it.
        let mut plane: [c_char; 128] = [0; 128];
        for (to, from) in plane.iter_mut().zip(c"IOService".to_bytes()) {
            *to = from.cast_signed();
        }
        let mut parent = 0;
        // SAFETY: `self.0` is a live object, `plane` is a name that ends with 0 and `parent` is valid for the
        // write. The caller owns the result, as `Entry` does.
        let result =
            unsafe { IORegistryEntryGetParentEntry(self.0, &raw mut plane, &raw mut parent) };
        if result == 0 { Self::new(parent) } else { None }
    }

    /// A property of this entry itself.
    fn property(&self, key: &str) -> Option<CFRetained<CFType>> {
        let key = CFString::from_str(key);
        // SAFETY: `self.0` is a live object and `key` a string; without an allocator the default one is used.
        unsafe { IORegistryEntryCreateCFProperty(self.0, Some(&key), None, 0) }
    }

    fn number(&self, key: &str) -> Option<i64> {
        number(&*self.property(key)?)
    }

    /// The vendor and product id.
    fn ids(&self) -> Option<(u16, u16)> {
        Some((
            u16::try_from(self.number("VendorID")?).ok()?,
            u16::try_from(self.number("ProductID")?).ok()?,
        ))
    }

    /// The number of the USB interface it is on.
    fn interface(&self) -> Option<u8> {
        let mut above = self.parent()?;
        for _ in 0..PARENTS {
            if let Some(number) = above.number("bInterfaceNumber") {
                return u8::try_from(number).ok();
            }
            above = above.parent()?;
        }
        None
    }

    /// `DeviceUsagePairs`. Empty when any of it cannot be read, which counts as a device that needs the permission.
    fn usages(&self) -> Vec<(u32, u32)> {
        let read = || -> Option<Vec<_>> {
            let pairs = self
                .property("DeviceUsagePairs")?
                .downcast::<CFArray>()
                .ok()?;
            // SAFETY: every object in a property list array is a CF object.
            let pairs = unsafe { pairs.cast_unchecked::<CFType>() };
            pairs.iter().map(|pair| usage(&pair)).collect()
        };
        read().unwrap_or_default()
    }

    fn describe(&self, vendor: u16, product: u16) -> Option<RawHid> {
        let text = |key| Some(self.property(key)?.downcast_ref::<CFString>()?.to_string());
        Some(RawHid {
            entry: self.id()?,
            vendor,
            product,
            usb: text("Transport").as_deref() == Some("USB"),
            interface: self.interface(),
            // A signed 32-bit number in some versions.
            location: self.number("LocationID").and_then(|n| {
                u32::try_from(n)
                    .ok()
                    .or_else(|| i32::try_from(n).ok().map(i32::cast_unsigned))
            }),
            serial: text("SerialNumber"),
            version: self
                .number("VersionNumber")
                .and_then(|n| u16::try_from(n).ok()),
            descriptor: self
                .property("ReportDescriptor")?
                .downcast_ref::<CFData>()?
                .to_vec(),
            usages: self.usages(),
        })
    }

    /// Whether the kernel marked it as one that needs the permission, or it has such a collection.
    fn needs_permission(&self, usages: &[(u32, u32)]) -> bool {
        let marked = self
            .property("RequiresTCCAuthorization")
            .and_then(|p| p.downcast_ref::<CFBoolean>().map(CFBoolean::as_bool));
        needs_input_monitoring(marked == Some(true), usages)
    }
}

impl Drop for Entry {
    fn drop(&mut self) {
        // The one reference this value owns.
        IOObjectRelease(self.0);
    }
}

fn number(value: &CFType) -> Option<i64> {
    value.downcast_ref::<CFNumber>()?.as_i64()
}

/// One dictionary of `DeviceUsagePairs`.
fn usage(pair: &CFType) -> Option<(u32, u32)> {
    let pair = pair.downcast_ref::<CFDictionary>()?;
    // SAFETY: the keys of a property list dictionary are strings and its values CF objects.
    let pair = unsafe { pair.cast_unchecked::<CFString, CFType>() };
    let get = |key| u32::try_from(number(&*pair.get(&CFString::from_static_str(key))?)?).ok();
    Some((get("DeviceUsagePage")?, get("DeviceUsage")?))
}

/// The HID devices whose vendor and product id `wanted` accepts. Nothing but these ids is read of any other.
/// Touches no device and never makes macOS ask for a permission.
///
/// # Errors
/// [`HidFailure::IoReturn`] when the registry cannot be read. A device that cannot be described is left out.
pub fn hid_devices(wanted: impl Fn(u16, u16) -> bool) -> Result<Vec<RawHid>, HidFailure> {
    const CLASS: &CStr = c"IOHIDDevice";
    autoreleasepool(|_| {
        // SAFETY: `CLASS` is a C string; the dictionary goes only to the matching call below.
        let Some(matching) = (unsafe { IOServiceMatching(CLASS.as_ptr()) }) else {
            return Err(HidFailure::Stopped);
        };
        // SAFETY: a `CFMutableDictionary` is a `CFDictionary`; its content is not looked at here.
        let matching = unsafe { CFRetained::cast_unchecked::<CFDictionary>(matching) };
        let mut all = 0;
        // SAFETY: as in `Entry::find`; `all` is valid for the write.
        let result =
            unsafe { IOServiceGetMatchingServices(MAIN_PORT, Some(matching), &raw mut all) };
        if result != 0 {
            return Err(HidFailure::IoReturn(result.cast_unsigned()));
        }
        // Without an iterator there is no device.
        let Some(all) = Entry::new(all) else {
            return Ok(Vec::new());
        };
        let entries = std::iter::from_fn(|| Entry::new(IOIteratorNext(all.0)));
        Ok(entries
            .filter_map(|entry| {
                let (vendor, product) = entry.ids()?;
                wanted(vendor, product).then(|| entry.describe(vendor, product))?
            })
            .collect())
    })
}

/// The device with this registry entry, if it is still there. As careful as [`hid_devices`].
#[must_use]
pub fn hid_device(entry: u64) -> Option<RawHid> {
    autoreleasepool(|_| {
        let found = Entry::find(entry)?;
        let (vendor, product) = found.ids()?;
        found.describe(vendor, product)
    })
}

/// Whether this program has the "Input Monitoring" permission. Only looks; macOS shows nothing.
#[must_use]
pub fn input_access() -> InputAccess {
    match IOHIDCheckAccess(IOHIDRequestType::ListenEvent) {
        IOHIDAccessType::Granted => InputAccess::Granted,
        IOHIDAccessType::Denied => InputAccess::Denied,
        _ => InputAccess::NotAsked,
    }
}

/// Makes macOS ask for the "Input Monitoring" permission, if nobody answered that yet, and waits for the answer.
/// Whether it is there afterwards.
///
/// Call it only when the person just asked for it, and never on the main thread.
#[must_use]
pub fn request_input_access() -> bool {
    IOHIDRequestAccess(IOHIDRequestType::ListenEvent)
}

type Answer<T> = SyncSender<Result<T, HidFailure>>;

enum Order {
    SetFeature(Vec<u8>, Answer<()>),
    GetFeature(usize, Answer<Vec<u8>>),
    SetNumberedFeature(Vec<u8>, Answer<()>),
    GetNumberedFeature(u8, usize, Answer<Vec<u8>>),
    Write(Vec<u8>, Answer<()>),
    Read(Duration, Answer<Option<Vec<u8>>>),
}

/// An open device. It closes when dropped.
#[derive(Debug)]
pub struct HidLink {
    /// `None` once a call was not answered in time: an answer that comes later belongs to no question.
    orders: Option<SyncSender<Order>>,
    closed: Receiver<()>,
}

impl HidLink {
    /// Opens the device with this registry entry, shared with macOS and every other program.
    ///
    /// # Errors
    /// [`HidFailure`]. When the permission is missing nothing is opened, and macOS asks nothing.
    pub fn open(entry: u64, purpose: HidUse) -> Result<Self, HidFailure> {
        let (orders, inbox) = sync_channel::<Order>(1);
        let (ready, opened) = sync_channel(1);
        let (done, closed) = sync_channel::<()>(1);
        std::thread::Builder::new()
            .name("dc-hid".to_owned())
            .spawn(move || {
                // Dropped at the end of the thread, after the device was closed.
                let _done = done;
                autoreleasepool(|_| match Device::open(entry, purpose) {
                    Ok(device) => {
                        // When nobody waits any more, `inbox` is closed too and the device closes at once.
                        let _ = ready.send(Ok(()));
                        device.serve(&inbox);
                    }
                    Err(failure) => {
                        let _ = ready.send(Err(failure));
                    }
                });
            })
            .map_err(|_| HidFailure::Stopped)?;
        let link = Self {
            orders: Some(orders),
            closed,
        };
        wait(&opened, HID_CALL_TIMEOUT)?;
        Ok(link)
    }

    fn ask<T>(
        &mut self,
        limit: Duration,
        order: impl FnOnce(Answer<T>) -> Order,
    ) -> Result<T, HidFailure> {
        let (answer, answered) = sync_channel(1);
        let orders = self.orders.as_ref().ok_or(HidFailure::Stopped)?;
        // One order at a time, so there is room for it.
        orders
            .try_send(order(answer))
            .map_err(|_| HidFailure::Stopped)?;
        let result = wait(&answered, limit.saturating_add(HID_CALL_TIMEOUT));
        if matches!(result, Err(HidFailure::TimedOut | HidFailure::Stopped)) {
            self.orders = None;
        }
        result
    }

    /// Sends a feature report of a device that numbers no reports.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn set_feature(&mut self, report: &[u8]) -> Result<(), HidFailure> {
        self.ask(Duration::ZERO, |a| Order::SetFeature(report.to_vec(), a))
    }

    /// Reads its feature report, of at most `length` bytes.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn feature(&mut self, length: usize) -> Result<Vec<u8>, HidFailure> {
        self.ask(Duration::ZERO, |a| Order::GetFeature(length, a))
    }

    /// Sends a feature report of a device that numbers them: it starts with its number, which is not 0.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn set_numbered_feature(&mut self, report: &[u8]) -> Result<(), HidFailure> {
        self.ask(Duration::ZERO, |a| {
            Order::SetNumberedFeature(report.to_vec(), a)
        })
    }

    /// Reads the feature report `number`, of at most `length` bytes with its number, which comes in front.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn numbered_feature(&mut self, number: u8, length: usize) -> Result<Vec<u8>, HidFailure> {
        self.ask(Duration::ZERO, |a| {
            Order::GetNumberedFeature(number, length, a)
        })
    }

    /// Sends an output report, which starts with its number (0 for none). Input reports that came before are
    /// forgotten: they answer somebody else.
    ///
    /// # Errors
    /// [`HidFailure`]; [`HidFailure::CarriesInput`] when it was not opened for [`HidUse::Reports`].
    pub fn write(&mut self, report: &[u8]) -> Result<(), HidFailure> {
        self.ask(Duration::ZERO, |a| Order::Write(report.to_vec(), a))
    }

    /// The next input report, with its number in front if the device numbers them; `None` when none came within
    /// `limit`.
    ///
    /// # Errors
    /// As [`Self::write`].
    pub fn read(&mut self, limit: Duration) -> Result<Option<Vec<u8>>, HidFailure> {
        self.ask(limit, |a| Order::Read(limit, a))
    }
}

impl Drop for HidLink {
    fn drop(&mut self) {
        self.orders = None;
        // The thread closes the device when no order can come any more, and then hangs up here.
        let _ = self.closed.recv_timeout(CLOSING);
    }
}

fn wait<T>(answer: &Receiver<Result<T, HidFailure>>, limit: Duration) -> Result<T, HidFailure> {
    match answer.recv_timeout(limit) {
        Ok(result) => result,
        Err(RecvTimeoutError::Timeout) => Err(HidFailure::TimedOut),
        Err(RecvTimeoutError::Disconnected) => Err(HidFailure::Stopped),
    }
}

/// An open device, on its thread. The fields are dropped in this order: `listening` is what the callback of
/// `hid` writes to.
struct Device {
    hid: CFRetained<IOHIDDevice>,
    listening: Option<Listening>,
    entry: u64,
    needs_permission: bool,
}

/// What macOS fills with input reports. Raw pointers, because macOS keeps both while the device is open.
struct Listening {
    buffer: NonNull<[u8; HID_REPORT_MAX]>,
    waiting: NonNull<RefCell<WaitingReports>>,
}

impl Listening {
    fn new() -> Self {
        Self {
            buffer: leak([0; HID_REPORT_MAX]),
            waiting: leak(RefCell::default()),
        }
    }

    fn waiting(&self) -> &RefCell<WaitingReports> {
        // SAFETY: from `leak` in `new`, freed only when `self` is dropped, and only shared references are made.
        unsafe { self.waiting.as_ref() }
    }
}

impl Drop for Listening {
    fn drop(&mut self) {
        // SAFETY: from `Box::leak`; the device that wrote to it was closed and released before (`Device`), and
        // the run loop that calls back is this thread's, which does not run again.
        let mut buffer = unsafe { Box::from_raw(self.buffer.as_ptr()) };
        overwrite(buffer.as_mut_slice());
        drop(buffer);
        // SAFETY: as above.
        drop(unsafe { Box::from_raw(self.waiting.as_ptr()) });
    }
}

fn leak<T>(value: T) -> NonNull<T> {
    NonNull::from(Box::leak(Box::new(value)))
}

impl Device {
    fn open(entry: u64, purpose: HidUse) -> Result<Self, HidFailure> {
        let service = Entry::find(entry).ok_or(HidFailure::Gone)?;
        let usages = service.usages();
        let needs_permission = service.needs_permission(&usages);
        // From here on macOS has nothing left to ask.
        may_open(purpose, needs_permission, &usages, input_access())?;
        let hid = IOHIDDevice::new(None, service.0).ok_or(HidFailure::Gone)?;
        let result = hid.open(kIOHIDOptionsTypeNone);
        let mut open = Self {
            hid,
            listening: None,
            entry,
            needs_permission,
        };
        open.check(result)?;
        if matches!(purpose, HidUse::Reports | HidUse::UndefinedReports) {
            open.listen()?;
        }
        Ok(open)
    }

    /// Receives input reports from now on. Only for a device whose every collection is the maker's own, which
    /// `may_open` has checked for [`HidUse::Reports`].
    fn listen(&mut self) -> Result<(), HidFailure> {
        let run_loop = CFRunLoop::current().ok_or(HidFailure::Stopped)?;
        // SAFETY: reading the extern static `kCFRunLoopDefaultMode`, which is always initialised.
        let mode = unsafe { kCFRunLoopDefaultMode }.ok_or(HidFailure::Stopped)?;
        let listening = self.listening.insert(Listening::new());
        let length = CFIndex::try_from(HID_REPORT_MAX).map_err(|_| HidFailure::Stopped)?;
        // SAFETY: the buffer has `length` bytes, and it and the context live until the device was closed and
        // released (`Device`); `on_report` has the type the call wants.
        unsafe {
            self.hid.register_input_report_callback(
                listening.buffer.cast::<u8>(),
                length,
                Some(on_report),
                listening.waiting.as_ptr().cast::<c_void>(),
            );
        }
        // SAFETY: the run loop is this thread's own, and the device is unscheduled from it before both go.
        unsafe { self.hid.schedule_with_run_loop(&run_loop, mode) };
        Ok(())
    }

    fn serve(&self, orders: &Receiver<Order>) {
        while let Ok(order) = orders.recv() {
            // An answer that nobody waits for any more is dropped.
            autoreleasepool(|_| match order {
                Order::SetFeature(report, answer) => {
                    let _ = answer.send(self.set(IOHIDReportType::Feature, 0, &report));
                }
                Order::GetFeature(length, answer) => {
                    let _ = answer.send(self.get_feature(0, length));
                }
                Order::SetNumberedFeature(report, answer) => {
                    let number = report.first().copied().unwrap_or(0);
                    let _ = answer.send(self.set(IOHIDReportType::Feature, number, &report));
                }
                Order::GetNumberedFeature(number, length, answer) => {
                    let _ = answer.send(self.get_feature(number, length));
                }
                Order::Write(report, answer) => {
                    let _ = answer.send(self.write(&report));
                }
                Order::Read(limit, answer) => {
                    let _ = answer.send(self.read(limit));
                }
            });
        }
    }

    fn check(&self, result: IOReturn) -> Result<(), HidFailure> {
        if result == 0 {
            return Ok(());
        }
        let there = Entry::find(self.entry).is_some();
        hid_failure(result, there, self.needs_permission).map_or(Ok(()), Err)
    }

    fn set(&self, kind: IOHIDReportType, number: u8, bytes: &[u8]) -> Result<(), HidFailure> {
        let length = CFIndex::try_from(bytes.len()).map_err(|_| HidFailure::Stopped)?;
        // SAFETY: the pointer is valid for `length` bytes during the call, which only reads them and does not
        // return before it is done.
        let result = unsafe {
            self.hid.set_report(
                kind,
                CFIndex::from(number),
                NonNull::from(bytes).cast::<u8>(),
                length,
            )
        };
        self.check(result)
    }

    fn get_feature(&self, number: u8, length: usize) -> Result<Vec<u8>, HidFailure> {
        let mut report = vec![0u8; length.min(HID_REPORT_MAX)];
        let mut got = CFIndex::try_from(report.len()).map_err(|_| HidFailure::Stopped)?;
        // SAFETY: the pointer is valid for `got` bytes during the call, which writes at most that many, puts their
        // number into `got` and does not return before it is done.
        let result = unsafe {
            self.hid.report(
                IOHIDReportType::Feature,
                CFIndex::from(number),
                NonNull::from(report.as_mut_slice()).cast::<u8>(),
                NonNull::from(&mut got),
            )
        };
        self.check(result)?;
        report.truncate(usize::try_from(got).unwrap_or(0));
        Ok(report)
    }

    fn write(&self, report: &[u8]) -> Result<(), HidFailure> {
        let listening = self.listening.as_ref().ok_or(HidFailure::CarriesInput)?;
        for _ in 0..ROUNDS {
            let came = pump(Duration::ZERO) == CFRunLoopRunResult::HandledSource;
            listening.waiting().borrow_mut().clear();
            if !came {
                break;
            }
        }
        let (number, bytes) = outgoing(report).ok_or(HidFailure::Stopped)?;
        self.set(IOHIDReportType::Output, number, bytes)
    }

    fn read(&self, limit: Duration) -> Result<Option<Vec<u8>>, HidFailure> {
        let listening = self.listening.as_ref().ok_or(HidFailure::CarriesInput)?;
        let start = Instant::now();
        loop {
            let left = limit.saturating_sub(start.elapsed());
            let ran = pump(left);
            // Released before the loop runs again: the callback borrows it.
            let next = listening.waiting().borrow_mut().pop();
            if next.is_some() {
                return Ok(next);
            }
            if left.is_zero() {
                break;
            }
            if ran == CFRunLoopRunResult::Finished {
                std::thread::sleep(IDLE.min(left));
            }
        }
        // A device that was pulled out says nothing either.
        match Entry::find(self.entry) {
            Some(_) => Ok(None),
            None => Err(HidFailure::Gone),
        }
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        if self.listening.is_some()
            && let Some(run_loop) = CFRunLoop::current()
            // SAFETY: reading the extern static `kCFRunLoopDefaultMode`, which is always initialised.
            && let Some(mode) = unsafe { kCFRunLoopDefaultMode }
        {
            // SAFETY: the run loop is this thread's own, the one the device was scheduled on in `listen`.
            unsafe { self.hid.unschedule_from_run_loop(&run_loop, mode) };
        }
        // Also after an open that failed: a device that another program holds is half open then, and closing one
        // that is not open does nothing.
        self.hid.close(kIOHIDOptionsTypeNone);
    }
}

/// Runs this thread's run loop until something happened, for at most `limit`.
fn pump(limit: Duration) -> CFRunLoopRunResult {
    // SAFETY: reading the extern static `kCFRunLoopDefaultMode`, which is always initialised.
    let mode = unsafe { kCFRunLoopDefaultMode };
    CFRunLoop::run_in_mode(mode, limit.as_secs_f64(), true)
}

/// An input report arrived. Runs on the device's thread, inside `pump`.
unsafe extern "C-unwind" fn on_report(
    context: *mut c_void,
    result: IOReturn,
    _sender: *mut c_void,
    _kind: IOHIDReportType,
    _number: u32,
    report: NonNull<u8>,
    length: CFIndex,
) {
    let Ok(length) = usize::try_from(length) else {
        return;
    };
    if result != 0 || length > HID_REPORT_MAX {
        return;
    }
    // SAFETY: `context` is `Listening::waiting`, which outlives the device (`Device`); only this thread uses it.
    let waiting = unsafe { &*context.cast::<RefCell<WaitingReports>>() };
    // SAFETY: macOS passes the buffer of `Listening`, filled with `length` bytes, and writes to it again only
    // after this returned.
    let bytes = unsafe { std::slice::from_raw_parts(report.as_ptr(), length) };
    if let Ok(mut waiting) = waiting.try_borrow_mut() {
        waiting.push(bytes);
    }
}
