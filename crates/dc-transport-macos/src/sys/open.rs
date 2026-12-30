//! Opening an RFCOMM channel: the service-record lookup and the open. Also the writer task and the
//! thread's registry of open channels, which RFCOMM and L2CAP (`l2cap.rs`) share.
//!
//! The registry is thread-local on `dc-iobluetooth`: only jobs and the turn's inbox drain reach
//! it. IOBluetooth calls the delegates on the main thread (`delegate.rs`), so a released channel
//! and its delegate are let go on the main thread, never on a later turn here: a later turn of
//! this thread says nothing about a callback still running there. The async side holds only a
//! channel id.

use super::delegate::{DcL2capDelegate, DcRfcommDelegate};
use super::list::{MacBluetooth, check_ready};
use super::runloop::{Job, inbox, release_on_main};
use crate::addr::address_string;
use crate::bridge::Bridge;
use crate::error::{MacError, from_ioreturn};
use crate::open_state::{
    DelegateFate, OpenStart, OpenStep, SDP_POLL, SDP_TIMEOUT, SdpLookup, channels_to_close,
    delegate_fate, open_start, query_start_failure_ends_open, sdp_next, whole_packet,
};
use crate::raw::{LINK_CAPACITY, OPEN_TIMEOUT, RawLink};
use crate::sink::{LinkSink, write_chunks};
use crate::stuck_link::{OpenOutcome, RESET_PAUSE};
use crate::writer::{WriterJob, run_writer};
use dc_core::steps::{LinkEnd, LinkNotes, LinkStep, RecordFrom, SystemCall};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::NSString;
use objc2_io_bluetooth::{
    IOBluetoothDevice, IOBluetoothL2CAPChannel, IOBluetoothRFCOMMChannel, IOBluetoothSDPUUID,
};
use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, sleep, timeout};

/// The next channel id. Ids are allocated on the async side, so a close guard exists before the
/// open job is queued; the guard's close job then always runs after the open job.
static NEXT_CHANNEL: AtomicU64 = AtomicU64::new(1);

/// An open (or opening) channel and the delegate that serves it.
pub(super) struct OpenChannel {
    /// The device it is to.
    pub(super) addr: [u8; 6],
    pub(super) link: Channel,
    pub(super) notes: LinkNotes,
}

/// A channel of either kind with its delegate.
pub(super) enum Channel {
    Rfcomm(
        Retained<IOBluetoothRFCOMMChannel>,
        Retained<DcRfcommDelegate>,
    ),
    L2cap(Retained<IOBluetoothL2CAPChannel>, Retained<DcL2capDelegate>),
}

impl Channel {
    fn close_sink(&self) {
        match self {
            Self::Rfcomm(_, delegate) => delegate.close_sink(),
            Self::L2cap(_, delegate) => delegate.close_sink(),
        }
    }

    fn host_closed(&self) -> bool {
        match self {
            Self::Rfcomm(_, delegate) => delegate.host_closed(),
            Self::L2cap(_, delegate) => delegate.host_closed(),
        }
    }

    /// Takes the delegate off the channel, so it is not messaged again.
    fn detach(&self) -> i32 {
        match self {
            // SAFETY: a plain call on a live channel; nil clears the delegate, so the delegate we
            // are about to retire is not messaged again. Our assumption, not stated by the header
            // text (objc2-io-bluetooth 0.3.2 `IOBluetoothRFCOMMChannel.rs`, `setDelegate:`, read
            // 2026-12-01): pending hardware check HW-M. The channel may not retain its delegate
            // (10.6+), so the fate below never frees one whose detach failed.
            Self::Rfcomm(channel, _) => unsafe { channel.setDelegate(None) },
            // SAFETY: as above for L2CAP, whose header says the channel retains its delegate
            // (objc2-io-bluetooth 0.3.2 `IOBluetoothL2CAPChannel.rs`, `setDelegate:`, read
            // 2026-12-30): never tried on a Mac.
            Self::L2cap(channel, _) => unsafe { channel.setDelegate(None) },
        }
    }

    /// Closes our channel only, never the device's connection.
    fn close(&self) -> i32 {
        match self {
            // SAFETY: a plain call on a live channel; "Close the channel", returning an
            // `IOReturn` (derived-doc: objc2-io-bluetooth 0.3.2 `IOBluetoothRFCOMMChannel.rs`,
            // `closeChannel`, read 2026-12-01).
            Self::Rfcomm(channel, _) => unsafe { channel.closeChannel() },
            // SAFETY: as above (`IOBluetoothL2CAPChannel.rs`, `closeChannel`, read 2026-12-30:
            // only the client that opened the channel may call it, which we are).
            Self::L2cap(channel, _) => unsafe { channel.closeChannel() },
        }
    }
}

thread_local! {
    /// The channels this thread has open, by id. Touched only by jobs and the inbox drain, which
    /// run on the `dc-iobluetooth` thread; never by a delegate callback.
    static CHANNELS: RefCell<HashMap<u64, OpenChannel>> = RefCell::new(HashMap::new());
}

/// Turns an `IOReturn` into a result.
fn io_result(status: i32) -> Result<(), MacError> {
    from_ioreturn(status).map_or(Ok(()), Err)
}

/// As [`io_result`]; a failure is told with its code as macOS gave it, which [`MacError`] groups.
fn noted(status: i32, call: SystemCall, notes: &LinkNotes) -> Result<(), MacError> {
    if status != 0 {
        notes.failed(call, status.cast_unsigned());
    }
    io_result(status)
}

/// The paired, connected device at `addr`.
pub(super) fn paired_connected_device(
    addr: [u8; 6],
) -> Result<Retained<IOBluetoothDevice>, MacError> {
    check_ready()?;
    let text = NSString::from_str(&address_string(addr));
    // SAFETY: a class method taking a live string; nil (no such device) is read as `None`.
    let device = unsafe { IOBluetoothDevice::deviceWithAddressString(Some(&text)) }
        .ok_or(MacError::NotPaired)?;
    // SAFETY: a plain property read on a live device object.
    if !unsafe { device.isPaired() } {
        return Err(MacError::NotPaired);
    }
    // SAFETY: a plain property read on a live device object.
    if !unsafe { device.isConnected() } {
        return Err(MacError::NotConnected);
    }
    // macOS dropped its audio and we let it go (`audio_rule.rs`): not opened again until the
    // release clears, or our channel would hold the link up once more.
    if super::notify::audio_released(addr) {
        return Err(MacError::NotConnected);
    }
    Ok(device)
}

/// Reads the cached service record for `service`: its RFCOMM channel ID, or `None` when macOS has
/// no such record yet.
fn sdp_lookup(addr: [u8; 6], service: [u8; 16], notes: &LinkNotes) -> Result<Option<u8>, MacError> {
    let device = paired_connected_device(addr)?;
    // SAFETY: `service` is a live 16-byte buffer and the length says 16, so the read stays inside
    // it. Whether the call copies the bytes is not stated by the binding (objc2-io-bluetooth
    // 0.3.2 `IOBluetoothSDPUUID.rs`, read 2026-12-01); `service` outlives the call either way.
    let uuid = unsafe { IOBluetoothSDPUUID::uuidWithBytes_length(service.as_ptr().cast(), 16) }
        .ok_or(MacError::ServiceNotFound)?;
    // SAFETY: a lookup on a live device with a live UUID object; reads the cached records.
    let Some(record) = (unsafe { device.getServiceRecordForUUID(Some(&uuid)) }) else {
        return Ok(None);
    };
    let mut channel_id: u8 = 0;
    // SAFETY: `channel_id` is a live, writable `u8`, which is what `BluetoothRFCOMMChannelID` is
    // (derived-doc: objc2-io-bluetooth 0.3.2 `Bluetooth.rs:6039` and `IOBluetoothSDPServiceRecord.rs`
    // `getRFCOMMChannelID:`, read 2026-12-01).
    let status = unsafe { record.getRFCOMMChannelID(&raw mut channel_id) };
    noted(status, SystemCall::ReadRecord, notes)?;
    Ok(Some(channel_id))
}

/// Starts one asynchronous SDP query. With no target, macOS makes no callback; `open` polls the
/// cache instead (derived-doc: `IOBluetoothDevice performSDPQuery:`, read 2026-12-01).
fn sdp_query(addr: [u8; 6], notes: &LinkNotes) -> Result<(), MacError> {
    let device = paired_connected_device(addr)?;
    // SAFETY: a plain call on a live device; a nil target is documented as allowed, with no
    // callback (derived-doc: objc2-io-bluetooth 0.3.2 `IOBluetoothDevice.rs` `performSDPQuery:`,
    // read 2026-12-01).
    let status = unsafe { device.performSDPQuery(None) };
    noted(status, SystemCall::AskDevice, notes)
}

/// Starts opening RFCOMM channel `rfcomm_id` and registers it under `id`. The outcome arrives on
/// the delegate, which answers through `answer`.
fn open_channel(
    id: u64,
    addr: [u8; 6],
    rfcomm_id: u8,
    sink: LinkSink,
    answer: oneshot::Sender<OpenStep>,
    notes: LinkNotes,
) -> Result<(), MacError> {
    let device = paired_connected_device(addr)?;
    let inbox = inbox().ok_or(MacError::Stopped)?;
    let delegate = DcRfcommDelegate::new(id, sink, answer, inbox, notes.clone());
    let mut channel: Option<Retained<IOBluetoothRFCOMMChannel>> = None;
    let as_object: &AnyObject = &delegate;
    // SAFETY: `channel` is a live out-parameter that objc2 writes back with the autoreleasing
    // convention; `as_object` is a live delegate implementing the channel delegate methods. The
    // open runs asynchronously and its outcome reaches the delegate on the main thread's run loop
    // (observed: macOS 26, device-center 0.1.10, Galaxy Buds Pro on the owner's Mac, 2026-12-07),
    // which `delegate.rs` is built for.
    let status = unsafe {
        device.openRFCOMMChannelAsync_withChannelID_delegate(
            Some(&mut channel),
            rfcomm_id,
            Some(as_object),
        )
    };
    let started = noted(status, SystemCall::Open, &notes);
    let channel = match (open_start(started.is_ok(), channel.is_some()), channel) {
        (OpenStart::Register, Some(channel)) => channel,
        (OpenStart::Register, None) | (OpenStart::LeakDelegate, _) => {
            // The channel, if any, may still hold our unretained delegate: never free it (review
            // m2, C1 rule; audit 2026-12-07). A channel object that came back is dropped.
            std::mem::forget(delegate);
            return Err(started.err().unwrap_or(MacError::NotConnected));
        }
    };
    register(
        id,
        OpenChannel {
            addr,
            link: Channel::Rfcomm(channel, delegate),
            notes,
        },
    )
}

/// Puts an opening channel into this thread's registry.
pub(super) fn register(id: u64, entry: OpenChannel) -> Result<(), MacError> {
    let registered = CHANNELS.with(|channels| {
        if let Ok(mut map) = channels.try_borrow_mut() {
            map.insert(id, entry);
            true
        } else {
            std::mem::forget(entry);
            false
        }
    });
    if registered {
        Ok(())
    } else {
        Err(MacError::Stopped)
    }
}

/// Closes channel `id` and forgets it; a no-op for an unknown id.
///
/// The host's `rx` ends first, then the delegate is detached so no late callback reaches a
/// released object, then the channel closes.
pub(super) fn teardown(id: u64) {
    release_channel(id, true);
}

/// Forgets channel `id` after the device or system closed it (`rfcommChannelClosed:`): ends the
/// host's `rx` and detaches the delegate, but does not call `closeChannel` on a channel that is
/// already closing.
pub(super) fn forget_closed(id: u64) {
    release_channel(id, false);
}

fn release_channel(id: u64, close: bool) {
    let entry = CHANNELS.with(|channels| {
        channels
            .try_borrow_mut()
            .ok()
            .and_then(|mut map| map.remove(&id))
    });
    let Some(entry) = entry else {
        return;
    };
    entry.link.close_sink();
    let detached = entry.link.detach();
    let detach_error = io_result(detached).err();
    if let Some(error) = detach_error {
        tracing::debug!(kind = ?error, "detaching a channel delegate failed; leaking it on purpose");
    }
    if close {
        let closed = entry.link.close();
        if let Err(error) = io_result(closed) {
            tracing::debug!(kind = ?error, "closing the channel failed");
        }
    }
    match delegate_fate(detach_error.is_none()) {
        // Released behind any callback the main thread is running now.
        DelegateFate::Retire => release_on_main(entry),
        // A leak is safe, a use-after-free is not (review C1).
        DelegateFate::Leak => std::mem::forget(entry),
    }
}

/// The devices we hold a channel to, open or opening.
pub(super) fn held_addresses() -> BTreeSet<[u8; 6]> {
    CHANNELS.with(|channels| {
        channels
            .try_borrow()
            .map_or_default(|map| map.values().map(|entry| entry.addr).collect())
    })
}

/// Closes every channel we hold to `addr`: each host's `rx` ends, as on any close.
pub(super) fn close_device(addr: [u8; 6]) {
    let ids: Vec<u64> = CHANNELS.with(|channels| {
        channels.try_borrow().map_or_default(|map| {
            map.iter()
                .filter(|(_, entry)| entry.addr == addr)
                .map(|(id, _)| *id)
                .collect()
        })
    });
    for id in ids {
        teardown(id);
    }
}

/// Runs at every perform callback, after the inbox drain: closes every channel whose host
/// dropped its `rx` (review I3), which recovers a close job that could not be queued.
pub(super) fn on_turn() {
    let states: Vec<(u64, bool)> = CHANNELS.with(|channels| {
        channels.try_borrow().map_or_default(|map| {
            map.iter()
                .map(|(id, entry)| (*id, entry.link.host_closed()))
                .collect()
        })
    });
    for id in channels_to_close(&states) {
        teardown(id);
    }
}

/// Writes `data` to channel `id`: on RFCOMM one `writeSync` per MTU-sized chunk, on L2CAP the
/// whole of it as one packet. A failed write closes the channel, which ends the host's `rx`; writes
/// are never retried (A5).
///
/// `writeSync` blocks the run loop until the hardware has taken one frame of at most MTU bytes
/// (derived-doc: objc2-io-bluetooth 0.3.2 `IOBluetoothRFCOMMChannel.rs` `writeSync:length:`,
/// read 2026-12-01), and host frames are short protocol messages, so the pause is brief.
fn write_job(id: u64, data: &[u8]) {
    let channel = CHANNELS.with(|channels| {
        channels.try_borrow().ok().and_then(|map| {
            map.get(&id).map(|entry| {
                let link = match &entry.link {
                    Channel::Rfcomm(channel, _) => Writable::Rfcomm(channel.clone()),
                    Channel::L2cap(channel, _) => Writable::L2cap(channel.clone()),
                };
                (link, entry.notes.clone())
            })
        })
    });
    let Some((link, notes)) = channel else {
        // Already closed; the writer sees the channel end and stops.
        return;
    };
    match link {
        Writable::Rfcomm(channel) => write_rfcomm(id, &channel, data, &notes),
        Writable::L2cap(channel) => write_l2cap(id, &channel, data, &notes),
    }
}

/// The channel a write goes to, held apart from the registry while it is written.
enum Writable {
    Rfcomm(Retained<IOBluetoothRFCOMMChannel>),
    L2cap(Retained<IOBluetoothL2CAPChannel>),
}

fn write_rfcomm(id: u64, channel: &IOBluetoothRFCOMMChannel, data: &[u8], notes: &LinkNotes) {
    // SAFETY: a plain property read on a live channel.
    let mtu = unsafe { channel.getMTU() };
    for chunk in write_chunks(data, mtu) {
        let Ok(length) = u16::try_from(chunk.len()) else {
            teardown(id);
            return;
        };
        // SAFETY: `chunk` is a live buffer of `length` bytes, at most the channel MTU. The
        // parameter is `*mut c_void` only by the header's signature: IOBluetooth reads the
        // buffer and never writes it (review m9; the header text calls it "the data buffer to be
        // sent", objc2-io-bluetooth 0.3.2 `IOBluetoothRFCOMMChannel.rs`, read 2026-12-01).
        let status =
            unsafe { channel.writeSync_length(chunk.as_ptr().cast_mut().cast::<c_void>(), length) };
        if !written(id, status, notes) {
            return;
        }
    }
}

fn write_l2cap(id: u64, channel: &IOBluetoothL2CAPChannel, data: &[u8], notes: &LinkNotes) {
    // SAFETY: a plain property read on a live channel.
    let mtu = unsafe { channel.outgoingMTU() };
    let Some(length) = whole_packet(data.len(), mtu) else {
        notes.note(LinkStep::Ended(LinkEnd::WriteFailed));
        tracing::debug!(mtu, "a packet does not fit the channel; closing it");
        teardown(id);
        return;
    };
    // SAFETY: `data` is a live buffer of `length` bytes, at most the outgoing MTU. IOBluetooth
    // reads the buffer and never writes it ("the data buffer to be sent", objc2-io-bluetooth
    // 0.3.2 `IOBluetoothL2CAPChannel.rs`, `writeSync:length:`, read 2026-12-30).
    let status =
        unsafe { channel.writeSync_length(data.as_ptr().cast_mut().cast::<c_void>(), length) };
    written(id, status, notes);
}

/// Whether a write succeeded; a failed one closes channel `id`.
fn written(id: u64, status: i32, notes: &LinkNotes) -> bool {
    let Err(error) = noted(status, SystemCall::Write, notes) else {
        return true;
    };
    notes.note(LinkStep::Ended(LinkEnd::WriteFailed));
    tracing::debug!(kind = ?error, "a write failed; closing the channel");
    teardown(id);
    false
}

/// Closes channel `id` when dropped, unless disarmed. It covers a timed-out open and a dropped
/// `open` future (D4); the close job runs after the open job, which was queued first.
struct CloseOnDrop {
    bridge: Bridge<Job>,
    id: u64,
    armed: bool,
}

impl CloseOnDrop {
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for CloseOnDrop {
    fn drop(&mut self) {
        if self.armed {
            let id = self.id;
            if let Err(error) = self.bridge.send(Box::new(move || teardown(id))) {
                tracing::debug!(kind = ?error, "could not queue the close of an unfinished open");
            }
        }
    }
}

/// What the writer asks of the thread, as a job.
fn writer_job(id: u64, job: WriterJob) -> Job {
    match job {
        WriterJob::Write(data) => Box::new(move || write_job(id, &data)),
        WriterJob::Close => Box::new(move || teardown(id)),
    }
}

impl MacBluetooth {
    /// Records how an open of `addr` ended; resets a stuck link when the rule says so
    /// (`stuck_link.rs`). The reset runs in its own task, so it completes even if the caller's
    /// open is dropped: a link is never left down. The manager sees the disconnect and the
    /// connect it causes, and opens again.
    fn after_open(&self, addr: [u8; 6], outcome: OpenOutcome) {
        let reset = self
            .stuck
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .after_open(addr, outcome, std::time::Instant::now());
        if !reset {
            return;
        }
        tracing::info!(
            "the control channel was refused over a live link; dropping the link once and dialling the device again"
        );
        let this = self.clone();
        tokio::spawn(async move {
            if let Err(error) = this.disconnect(addr).await {
                tracing::debug!(kind = ?error, "dropping a stuck link failed");
            }
            sleep(RESET_PAUSE).await;
            if let Err(error) = this.connect(addr).await {
                tracing::debug!(kind = ?error, "dialling the device after a link reset failed");
            }
        });
    }

    /// Finds the RFCOMM channel ID of `service` in the device's service records: one SDP query
    /// if it is not cached, then a wait for the records until [`SDP_TIMEOUT`].
    async fn rfcomm_channel_id(
        &self,
        addr: [u8; 6],
        service: [u8; 16],
        notes: &LinkNotes,
    ) -> Result<u8, MacError> {
        let started = Instant::now();
        let mut queried = false;
        loop {
            let told = notes.clone();
            let found = self.call(move || sdp_lookup(addr, service, &told)).await?;
            if !queried {
                notes.note(LinkStep::DeviceReady);
            }
            match sdp_next(found, queried, started.elapsed() >= SDP_TIMEOUT) {
                SdpLookup::Found(id) => {
                    notes.note(LinkStep::ServiceFound {
                        channel: Some(id),
                        from: if queried {
                            RecordFrom::Device
                        } else {
                            RecordFrom::Cache
                        },
                    });
                    return Ok(id);
                }
                SdpLookup::QueryOnce => {
                    notes.note(LinkStep::AskingDevice);
                    let told = notes.clone();
                    match self.call(move || sdp_query(addr, &told)).await {
                        Ok(()) => {}
                        Err(error) if query_start_failure_ends_open(error) => return Err(error),
                        // The cache is still read until the deadline (`open_state.rs`).
                        Err(error) => {
                            tracing::debug!(kind = ?error, "SDP query did not start; reading the cache");
                        }
                    }
                    queried = true;
                }
                SdpLookup::Wait => sleep(SDP_POLL).await,
                SdpLookup::NotFound => {
                    notes.note(LinkStep::ServiceMissing);
                    return Err(MacError::ServiceNotFound);
                }
            }
        }
    }

    /// Opens the RFCOMM channel of `service` on the paired, connected device at `addr`.
    ///
    /// Dropping the returned future, a timeout, or dropping either half of the [`RawLink`] closes
    /// the OS channel (D4). The link ends (`rx` yields `None`) when the device or an overflow
    /// closes it. Each step on the way is told to `notes`.
    ///
    /// # Errors
    /// `NotPaired`, `NotConnected`, `ServiceNotFound`, `Timeout`, or the open's own error.
    pub async fn open_rfcomm(
        &self,
        addr: [u8; 6],
        service: [u8; 16],
        notes: LinkNotes,
    ) -> Result<RawLink, MacError> {
        let rfcomm_id = self.rfcomm_channel_id(addr, service, &notes).await?;
        notes.note(LinkStep::Opening);
        let start = move |id, sink, answer| open_channel(id, addr, rfcomm_id, sink, answer, notes);
        let (link, outcome) = self.open_with(start).await;
        if let Some(outcome) = outcome {
            self.after_open(addr, outcome);
        }
        link
    }

    /// Runs the job `start`, which opens a channel and registers it, waits for the delegate's
    /// answer and starts the writer. Also says how the open ended, once it was started, for the
    /// stuck-link recovery of RFCOMM.
    ///
    /// Dropping the returned future, a timeout, or dropping either half of the [`RawLink`] closes
    /// the OS channel (D4).
    pub(super) async fn open_with(
        &self,
        start: impl FnOnce(u64, LinkSink, oneshot::Sender<OpenStep>) -> Result<(), MacError>
        + Send
        + 'static,
    ) -> (Result<RawLink, MacError>, Option<OpenOutcome>) {
        let id = NEXT_CHANNEL.fetch_add(1, Ordering::Relaxed);
        let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
        let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
        let (sink, ended) = LinkSink::new(to_host.clone());
        let (answer, opened) = oneshot::channel();
        let mut guard = CloseOnDrop {
            bridge: self.bridge.clone(),
            id,
            armed: true,
        };
        if let Err(error) = self.call(move || start(id, sink, answer)).await {
            return (Err(error), None);
        }
        let answer = timeout(OPEN_TIMEOUT, opened).await;
        let outcome = Some(match &answer {
            Ok(Ok(OpenStep::Opened)) => OpenOutcome::Opened,
            // The device was connected when the open started (`paired_connected_device`).
            Err(_elapsed) => OpenOutcome::TimedOutOverLiveLink,
            Ok(Err(_) | Ok(OpenStep::Failed(_) | OpenStep::Closed)) => OpenOutcome::OtherFailure,
        });
        let failed = match answer {
            Err(_elapsed) => Some(MacError::Timeout),
            Ok(Err(_dropped)) => Some(MacError::Stopped),
            Ok(Ok(OpenStep::Failed(error))) => Some(error),
            Ok(Ok(OpenStep::Closed)) => Some(MacError::NotConnected),
            Ok(Ok(OpenStep::Opened)) => None,
        };
        if let Some(error) = failed {
            return (Err(error), outcome);
        }
        guard.disarm();
        let bridge = self.bridge.clone();
        tokio::spawn(async move {
            let ended = run_writer(from_host, to_host, ended, move |job| {
                bridge.send(writer_job(id, job))
            })
            .await;
            if let Err(error) = ended {
                tracing::debug!(kind = ?error, "a channel writer ended with an error");
            }
        });
        (Ok(RawLink { rx, tx }), outcome)
    }
}
