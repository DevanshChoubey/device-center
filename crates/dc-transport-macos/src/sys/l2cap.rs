//! Opening an L2CAP channel to a protocol service multiplexer: what Apple's accessory link on
//! AirPods is. Never tried on a Mac.
//!
//! Only the asynchronous `openL2CAPChannelAsync:withPSM:delegate:` is used, on a device that is
//! paired and connected at that moment. Apple's header text says this call would open the
//! baseband connection if it were down, so the check comes first, in the same job
//! (derived-doc: objc2-io-bluetooth 0.3.2 `IOBluetoothDevice.rs`,
//! `openL2CAPChannelAsync:withPSM:delegate:`, read 2026-12-30,
//! <https://developer.apple.com/documentation/iobluetooth/iobluetoothdevice/openl2capchannelasync(_:withpsm:delegate:)>).
//!
//! Only our own channel is ever closed, never the device's connection, and the stuck-link
//! recovery of RFCOMM, which drops the connection, does not apply here.

use super::delegate::DcL2capDelegate;
use super::list::MacBluetooth;
use super::open::{Channel, OpenChannel, paired_connected_device, register};
use super::runloop::inbox;
use crate::error::{MacError, from_ioreturn};
use crate::open_state::{OpenStart, OpenStep, open_start};
use crate::raw::RawLink;
use crate::sink::LinkSink;
use dc_core::steps::{LinkNotes, LinkStep, SystemCall};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_io_bluetooth::IOBluetoothL2CAPChannel;
use tokio::sync::oneshot;

/// Starts opening the channel to `psm` and registers it under `id`. The outcome arrives on the
/// delegate, which answers through `answer`.
fn open_channel(
    id: u64,
    addr: [u8; 6],
    psm: u16,
    sink: LinkSink,
    answer: oneshot::Sender<OpenStep>,
    notes: LinkNotes,
) -> Result<(), MacError> {
    let device = paired_connected_device(addr)?;
    let inbox = inbox().ok_or(MacError::Stopped)?;
    let delegate = DcL2capDelegate::new(id, sink, answer, inbox, notes.clone());
    let mut channel: Option<Retained<IOBluetoothL2CAPChannel>> = None;
    let as_object: &AnyObject = &delegate;
    // SAFETY: `channel` is a live out-parameter that objc2 writes back with the autoreleasing
    // convention; `as_object` is a live delegate implementing the channel delegate methods. The
    // open runs asynchronously and its outcome reaches the delegate.
    let status = unsafe {
        device.openL2CAPChannelAsync_withPSM_delegate(Some(&mut channel), psm, Some(as_object))
    };
    if status != 0 {
        notes.failed(SystemCall::Open, status.cast_unsigned());
    }
    let started = from_ioreturn(status).map_or(Ok(()), Err);
    let channel = match (open_start(started.is_ok(), channel.is_some()), channel) {
        (OpenStart::Register, Some(channel)) => channel,
        (OpenStart::Register, None) | (OpenStart::LeakDelegate, _) => {
            // As for RFCOMM: the channel, if any, may still hold the delegate, so never free it.
            std::mem::forget(delegate);
            return Err(started.err().unwrap_or(MacError::NotConnected));
        }
    };
    register(
        id,
        OpenChannel {
            addr,
            link: Channel::L2cap(channel, delegate),
            notes,
        },
    )
}

impl MacBluetooth {
    /// Opens an L2CAP channel to `psm` on the paired, connected device at `addr`, one packet per
    /// chunk each way. No service record is looked up and no baseband connection is opened.
    ///
    /// Dropping the returned future, a timeout, or dropping either half of the [`RawLink`] closes
    /// our channel (D4). A packet larger than the channel's outgoing MTU closes it.
    ///
    /// # Errors
    /// `NotPaired`, `NotConnected`, `Timeout`, or the open's own error.
    pub async fn open_l2cap(
        &self,
        addr: [u8; 6],
        psm: u16,
        notes: LinkNotes,
    ) -> Result<RawLink, MacError> {
        notes.note(LinkStep::Opening);
        let start = move |id, sink, answer| open_channel(id, addr, psm, sink, answer, notes);
        self.open_with(start).await.0
    }
}
