//! Opening an RFCOMM link: find the service, connect a `StreamSocket`, and pump bytes both ways.

use std::sync::{Arc, Mutex, PoisonError};

use dc_core::steps::{LinkNotes, LinkStep, RecordFrom, SystemCall, SystemCode};
use tokio::runtime::Handle;
use windows::Devices::Bluetooth::Rfcomm::{RfcommDeviceServicesResult, RfcommServiceId};
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice};
use windows::Networking::HostName;
use windows::Networking::Sockets::StreamSocket;
use windows::Storage::Streams::{Buffer, DataReader, DataWriter, InputStreamOptions};
use windows::core::{GUID, HSTRING};

use super::cancel::awaited;
use super::{is_null_result, timeout, win_error};
use crate::addr::addr_to_u64;
use crate::error::{WinError, from_bluetooth_error};
use crate::guid::guid_u128;
use crate::link::{LinkIo, start};
use crate::lookup::{FIRST, Lookup, Next, after_failure, after_lookup};
use crate::raw::{OPEN_TIMEOUT, READ_CHUNK_U32, RawLink};
use crate::stream::{EndReason, WriteStep, read_len, store_end_reason};

/// Closes the socket when dropped, so a timeout or a dropped `open` leaves no channel behind.
struct SocketGuard(Option<StreamSocket>);

impl SocketGuard {
    fn new(socket: StreamSocket) -> Self {
        Self(Some(socket))
    }

    /// A clone of the socket, for a link task. `None` only after `close`.
    fn handle(&self) -> Option<StreamSocket> {
        self.0.clone()
    }

    /// Closes now and returns the HRESULT of a failed close.
    fn close(&mut self) -> Result<(), u32> {
        match self.0.take() {
            Some(socket) => socket.Close().map_err(|e| e.code().0.cast_unsigned()),
            None => Ok(()),
        }
    }
}

impl Drop for SocketGuard {
    fn drop(&mut self) {
        // A drop cannot report a failed close; the supervisor closes explicitly and logs it.
        // Whether Close also ends a pending read is `pending` until hardware step W-6; the reader
        // is aborted (and its read cancelled) regardless.
        let _ = self.close();
    }
}

/// Opens the link within [`OPEN_TIMEOUT`]. Dropping the future cancels every pending operation
/// (each await is behind a cancel guard) and closes the socket.
pub(super) async fn open_rfcomm(
    handle: &Handle,
    addr: [u8; 6],
    service: [u8; 16],
    notes: LinkNotes,
) -> Result<RawLink, WinError> {
    let connecting = connect(handle, addr, service, notes);
    timeout(handle, OPEN_TIMEOUT, connecting)
        .await
        .map_err(|_| WinError::Timeout)?
}

/// As `win_error`; the failed call is told with Windows' own code, which [`WinError`] groups.
fn told(e: &windows::core::Error, call: SystemCall, notes: &LinkNotes) -> WinError {
    notes.failed(call, code(e));
    win_error(e)
}

async fn connect(
    handle: &Handle,
    addr: [u8; 6],
    service: [u8; 16],
    notes: LinkNotes,
) -> Result<RawLink, WinError> {
    let device = match awaited!(BluetoothDevice::FromBluetoothAddressAsync(addr_to_u64(
        addr
    ))) {
        Ok(d) => d,
        Err(e) if is_null_result(&e) => return Err(WinError::NotPaired),
        Err(e) => return Err(win_error(&e)),
    };
    if device.ConnectionStatus().map_err(|e| win_error(&e))? != BluetoothConnectionStatus::Connected
    {
        return Err(WinError::NotConnected);
    }
    notes.note(LinkStep::DeviceReady);
    let id = RfcommServiceId::FromUuid(GUID::from_u128(guid_u128(service)))
        .map_err(|e| win_error(&e))?;
    // Cached records first, then the device; a stale cached record gets one fresh retry
    // (`lookup.rs`).
    let mut lookup = FIRST;
    let socket = loop {
        let from = match lookup {
            Lookup::Cached => RecordFrom::Cache,
            Lookup::Fresh => {
                notes.note(LinkStep::AskingDevice);
                RecordFrom::Device
            }
        };
        let next = match find_target(&device, &id, lookup, &notes).await {
            Ok(Some((host, name))) => {
                // Windows gives a name to connect to, not the channel's number.
                let channel = None;
                notes.note(LinkStep::ServiceFound { channel, from });
                notes.note(LinkStep::Opening);
                match connect_socket(&host, &name, &notes).await {
                    Ok(socket) => break socket,
                    Err(error) => after_failure(lookup, error),
                }
            }
            Ok(None) => after_lookup(lookup, false),
            Err(error) => after_failure(lookup, error),
        };
        match next {
            Next::LookUp(again) => lookup = again,
            Next::Fail(error) => {
                if error == WinError::ServiceNotFound {
                    notes.note(LinkStep::ServiceMissing);
                }
                return Err(error);
            }
            // Neither rule answers `Connect` for a lookup that found nothing or a failure.
            Next::Connect => return Err(WinError::ServiceNotFound),
        }
    };
    let sock = socket.handle().ok_or(WinError::NotConnected)?;
    // The stream interfaces are `!Send`: each task takes its stream from the (Send) socket itself.
    // Fetching them here too surfaces a failure as an open error, not a silent dead link.
    sock.InputStream().map_err(|e| win_error(&e))?;
    // The writer is created here, so a failure is an open error, not a link that is lost at once.
    let output = sock.OutputStream().map_err(|e| win_error(&e))?;
    let data_writer = DataWriter::CreateDataWriter(&output).map_err(|e| win_error(&e))?;

    // Spawned on the runtime captured at `WinBluetooth::new`, so no executor can panic here.
    let io = Arc::new(WinIo {
        socket: Mutex::new(socket),
        writer: data_writer,
    });
    let (link, supervisor) = start(handle, io);
    notes.note(LinkStep::Opened);
    handle.spawn(async move {
        if let Ok(closed) = supervisor.await
            && let Some(reason) = closed.reason
        {
            reason.tell(&notes);
        }
    });
    tracing::debug!("rfcomm link open");
    Ok(link)
}

/// The service's connection target from `lookup`'s records; `None` when they list none.
async fn find_target(
    device: &BluetoothDevice,
    id: &RfcommServiceId,
    lookup: Lookup,
    notes: &LinkNotes,
) -> Result<Option<(HostName, HSTRING)>, WinError> {
    let mode = match lookup {
        Lookup::Cached => BluetoothCacheMode::Cached,
        Lookup::Fresh => BluetoothCacheMode::Uncached,
    };
    let result = awaited!(device.GetRfcommServicesForIdWithCacheModeAsync(id, mode))
        .map_err(|e| told(&e, SystemCall::AskDevice, notes))?;
    let status = result.Error().map_err(|e| win_error(&e))?.0;
    if let Some(e) = from_bluetooth_error(status) {
        notes.note(LinkStep::Status {
            call: SystemCall::AskDevice,
            code: SystemCode::Number(i64::from(status)),
        });
        return Err(e);
    }
    match connection_target(&result) {
        Ok(target) => Ok(Some(target)),
        Err(WinError::ServiceNotFound) => Ok(None),
        Err(other) => Err(other),
    }
}

/// A socket connected to `host` and `name`, closed again if the connect fails.
async fn connect_socket(
    host: &HostName,
    name: &HSTRING,
    notes: &LinkNotes,
) -> Result<SocketGuard, WinError> {
    let socket = SocketGuard::new(StreamSocket::new().map_err(|e| win_error(&e))?);
    let sock = socket.handle().ok_or(WinError::NotConnected)?;
    // `pending` until hardware step W-6: the two-argument ConnectAsync is used, so the protection
    // level is whatever Windows picks for the service. Microsoft's StreamSocket.ConnectAsync page
    // (https://learn.microsoft.com/en-us/uwp/api/windows.networking.sockets.streamsocket.connectasync,
    // read 2026-12-01) does not say which level this overload uses. W-6 records the negotiated
    // RfcommDeviceService.ProtectionLevel against MaxProtectionLevel on the XM4.
    awaited!(sock.ConnectAsync(host, name)).map_err(|e| told(&e, SystemCall::Open, notes))?;
    Ok(socket)
}

/// The first service's host and service name. Sync, so the `!Send` collection never lives
/// across an await.
fn connection_target(result: &RfcommDeviceServicesResult) -> Result<(HostName, HSTRING), WinError> {
    let services = result.Services().map_err(|e| win_error(&e))?;
    if services.Size().map_err(|e| win_error(&e))? == 0 {
        return Err(WinError::ServiceNotFound);
    }
    let svc = services.GetAt(0).map_err(|e| win_error(&e))?;
    let host = svc.ConnectionHostName().map_err(|e| win_error(&e))?;
    let name = svc.ConnectionServiceName().map_err(|e| win_error(&e))?;
    Ok((host, name))
}

/// The WinRT side of an open link: the socket (closed on drop) and the one data writer.
struct WinIo {
    socket: Mutex<SocketGuard>,
    writer: DataWriter,
}

impl WinIo {
    /// The socket for a read; `None` once the link is closed.
    fn socket(&self) -> Option<StreamSocket> {
        self.socket
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .handle()
    }
}

/// The HRESULT of a WinRT error.
fn code(e: &windows::core::Error) -> u32 {
    e.code().0.cast_unsigned()
}

/// `RO_E_CLOSED`: the object was used after it was closed.
const RO_E_CLOSED: u32 = 0x8000_0013;

impl LinkIo for WinIo {
    async fn read(&self) -> Result<Vec<u8>, u32> {
        let socket = self.socket().ok_or(RO_E_CLOSED)?;
        let chunk = READ_CHUNK_U32;
        let buf = Buffer::Create(chunk).map_err(|e| code(&e))?;
        // The `!Send` stream interface is dropped before the await; the operation is `Send`.
        let op = socket
            .InputStream()
            .and_then(|input| input.ReadAsync(&buf, chunk, InputStreamOptions::Partial));
        let done = awaited!(op).map_err(|e| code(&e))?;
        let len = done.Length().map_err(|e| code(&e))?;
        let mut bytes = vec![0u8; read_len(len, chunk)?];
        DataReader::FromBuffer(&done)
            .and_then(|r| r.ReadBytes(&mut bytes))
            .map_err(|e| code(&e))?;
        Ok(bytes)
    }

    async fn write(&self, chunk: &[u8]) -> Result<(), EndReason> {
        let writer = &self.writer;
        if let Err(e) = writer.WriteBytes(chunk) {
            return Err(EndReason::WriteFailed(WriteStep::WriteBytes, code(&e)));
        }
        match awaited!(writer.StoreAsync()) {
            Ok(stored) => {
                if let Some(reason) = store_end_reason(stored, chunk.len()) {
                    return Err(reason);
                }
            }
            Err(e) => return Err(EndReason::WriteFailed(WriteStep::StoreAsync, code(&e))),
        }
        awaited!(writer.FlushAsync())
            .map(|_| ())
            .map_err(|e| EndReason::WriteFailed(WriteStep::FlushAsync, code(&e)))
    }

    fn close(&self) -> Result<(), u32> {
        self.socket
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .close()
    }
}
