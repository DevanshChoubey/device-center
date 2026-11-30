//! Opening an RFCOMM link: find the service, connect a `StreamSocket`, and pump bytes both ways.

use tokio::runtime::Handle;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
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
use crate::raw::{LINK_CAPACITY, OPEN_TIMEOUT, READ_CHUNK_U32, RawLink};
use crate::stream::{
    EndReason, Half, LinkEnd, WriteStep, read_end_reason, read_len, store_end_reason, teardown,
};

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
) -> Result<RawLink, WinError> {
    timeout(handle, OPEN_TIMEOUT, connect(handle, addr, service))
        .await
        .map_err(|_| WinError::Timeout)?
}

async fn connect(handle: &Handle, addr: [u8; 6], service: [u8; 16]) -> Result<RawLink, WinError> {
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
    let id = RfcommServiceId::FromUuid(GUID::from_u128(guid_u128(service)))
        .map_err(|e| win_error(&e))?;
    let result = awaited!(
        device.GetRfcommServicesForIdWithCacheModeAsync(&id, BluetoothCacheMode::Uncached)
    )
    .map_err(|e| win_error(&e))?;
    if let Some(e) = from_bluetooth_error(result.Error().map_err(|e| win_error(&e))?.0) {
        return Err(e);
    }
    let (host, name) = connection_target(&result)?;

    let socket = SocketGuard::new(StreamSocket::new().map_err(|e| win_error(&e))?);
    let sock = socket.handle().ok_or(WinError::NotConnected)?;
    // `pending` until hardware step W-6: the two-argument ConnectAsync is used, so the protection
    // level is whatever Windows picks for the service. Microsoft's StreamSocket.ConnectAsync page
    // (https://learn.microsoft.com/en-us/uwp/api/windows.networking.sockets.streamsocket.connectasync,
    // read 2026-12-01) does not say which level this overload uses. W-6 records the negotiated
    // RfcommDeviceService.ProtectionLevel against MaxProtectionLevel on the XM4.
    awaited!(sock.ConnectAsync(&host, &name)).map_err(|e| win_error(&e))?;
    // The stream interfaces are `!Send`: each task takes its stream from the (Send) socket itself.
    // Fetching them here too surfaces a failure as an open error, not a silent dead link.
    sock.InputStream().map_err(|e| win_error(&e))?;
    // The writer is created here, so a failure is an open error, not a link that is lost at once.
    let output = sock.OutputStream().map_err(|e| win_error(&e))?;
    let data_writer = DataWriter::CreateDataWriter(&output).map_err(|e| win_error(&e))?;

    let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
    let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
    let watch = to_host.clone();
    // Spawned on the runtime captured at `WinBluetooth::new`, so no executor can panic here.
    let reader = handle.spawn(read_loop(sock, to_host));
    let writer = handle.spawn(write_loop(data_writer, from_host));
    handle.spawn(supervise(socket, reader, writer, watch));
    tracing::debug!("rfcomm link open");
    Ok(RawLink { rx, tx })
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

/// Waits for the first end of the link, then aborts what is still alive and closes the socket.
async fn supervise(
    mut socket: SocketGuard,
    mut reader: JoinHandle<EndReason>,
    mut writer: JoinHandle<EndReason>,
    watch: mpsc::Sender<Vec<u8>>,
) {
    let (end, reason) = tokio::select! {
        r = &mut reader => (LinkEnd::Reader, r.ok()),
        r = &mut writer => (LinkEnd::Writer, r.ok()),
        () = watch.closed() => (LinkEnd::HostClosed, None),
    };
    let plan = teardown(end);
    for half in plan.abort {
        match half {
            Half::Reader => reader.abort(),
            Half::Writer => writer.abort(),
        }
    }
    // An aborted reader cancels its own read. The socket is always closed, whatever the end.
    let close = socket.close();
    drop(watch);
    let reason = reason.map_or_else(
        || "host closed or task aborted".to_owned(),
        |r| r.to_string(),
    );
    let close = close.map_or_else(
        |code| format!("failed ({code:#010x})"),
        |()| "ok".to_owned(),
    );
    tracing::debug!(%reason, %close, "rfcomm link closed");
}

/// Device to host, until EOF, a failed read or `rx` closing.
async fn read_loop(socket: StreamSocket, to_host: mpsc::Sender<Vec<u8>>) -> EndReason {
    loop {
        tokio::select! {
            () = to_host.closed() => return EndReason::HostDroppedRx,
            read = read_chunk(&socket) => {
                if let Some(reason) = read_end_reason(&read) {
                    return reason;
                }
                if let Ok(bytes) = read
                    && to_host.send(bytes).await.is_err()
                {
                    return EndReason::HostDroppedRx;
                }
            }
        }
    }
}

/// One partial read; the error is the HRESULT.
async fn read_chunk(socket: &StreamSocket) -> Result<Vec<u8>, u32> {
    let fail = |e: windows::core::Error| e.code().0.cast_unsigned();
    let chunk = READ_CHUNK_U32;
    let buf = Buffer::Create(chunk).map_err(fail)?;
    // The `!Send` stream interface is dropped before the await; the operation is `Send`.
    let op = socket
        .InputStream()
        .and_then(|input| input.ReadAsync(&buf, chunk, InputStreamOptions::Partial));
    let done = awaited!(op).map_err(fail)?;
    let len = done.Length().map_err(fail)?;
    let mut bytes = vec![0u8; read_len(len, chunk)?];
    DataReader::FromBuffer(&done)
        .and_then(|r| r.ReadBytes(&mut bytes))
        .map_err(fail)?;
    Ok(bytes)
}

/// Host to device, until `tx` is dropped or a write fails. A failed write is never retried.
async fn write_loop(writer: DataWriter, mut from_host: mpsc::Receiver<Vec<u8>>) -> EndReason {
    let fail = |e: windows::core::Error| e.code().0.cast_unsigned();
    while let Some(chunk) = from_host.recv().await {
        if let Err(e) = writer.WriteBytes(&chunk) {
            return EndReason::WriteFailed(WriteStep::WriteBytes, fail(e));
        }
        match awaited!(writer.StoreAsync()) {
            Ok(stored) => {
                if let Some(reason) = store_end_reason(stored, chunk.len()) {
                    return reason;
                }
            }
            Err(e) => return EndReason::WriteFailed(WriteStep::StoreAsync, fail(e)),
        }
        if let Err(e) = awaited!(writer.FlushAsync()) {
            return EndReason::WriteFailed(WriteStep::FlushAsync, fail(e));
        }
    }
    EndReason::HostDroppedTx
}
