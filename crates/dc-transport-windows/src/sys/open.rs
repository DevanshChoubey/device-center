//! Opening an RFCOMM link: find the service, connect a `StreamSocket`, and pump bytes both ways.

use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use windows::Devices::Bluetooth::Rfcomm::{RfcommDeviceServicesResult, RfcommServiceId};
use windows::Devices::Bluetooth::{BluetoothCacheMode, BluetoothConnectionStatus, BluetoothDevice};
use windows::Networking::HostName;
use windows::Networking::Sockets::StreamSocket;
use windows::Storage::Streams::{Buffer, DataReader, DataWriter, InputStreamOptions};
use windows::core::{GUID, HSTRING};

use super::cancel::awaited;
use super::{is_null_result, win_error};
use crate::addr::addr_to_u64;
use crate::error::{WinError, from_bluetooth_error};
use crate::guid::guid_u128;
use crate::raw::{LINK_CAPACITY, OPEN_TIMEOUT, READ_CHUNK, RawLink};
use crate::stream::{Half, LinkEnd, ReadOutcome, read_outcome, teardown};

/// Closes the socket when dropped, so a timeout or a dropped `open` leaves no channel behind.
struct SocketGuard(StreamSocket);

impl Drop for SocketGuard {
    fn drop(&mut self) {
        // A drop cannot report a failed close. Whether Close also ends a pending read is `pending`
        // until hardware step W-6; the reader is aborted (and its read cancelled) regardless.
        let _ = self.0.Close();
    }
}

/// Opens the link within [`OPEN_TIMEOUT`]. Dropping the future cancels every pending operation
/// (each await is behind a cancel guard) and closes the socket.
pub(super) async fn open_rfcomm(addr: [u8; 6], service: [u8; 16]) -> Result<RawLink, WinError> {
    tokio::time::timeout(OPEN_TIMEOUT, connect(addr, service))
        .await
        .map_err(|_| WinError::Timeout)?
}

async fn connect(addr: [u8; 6], service: [u8; 16]) -> Result<RawLink, WinError> {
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

    let socket = SocketGuard(StreamSocket::new().map_err(|e| win_error(&e))?);
    awaited!(socket.0.ConnectAsync(&host, &name)).map_err(|e| win_error(&e))?;
    // The stream interfaces are `!Send`: each task takes its stream from the (Send) socket itself.
    // Fetching them here too surfaces a failure as an open error, not a silent dead link.
    socket.0.InputStream().map_err(|e| win_error(&e))?;
    socket.0.OutputStream().map_err(|e| win_error(&e))?;

    let (to_host, rx) = mpsc::channel(LINK_CAPACITY);
    let (tx, from_host) = mpsc::channel(LINK_CAPACITY);
    let watch = to_host.clone();
    let reader = tokio::spawn(read_loop(socket.0.clone(), to_host));
    let writer = tokio::spawn(write_loop(socket.0.clone(), from_host));
    tokio::spawn(supervise(socket, reader, writer, watch));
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
    socket: SocketGuard,
    mut reader: JoinHandle<()>,
    mut writer: JoinHandle<()>,
    watch: mpsc::Sender<Vec<u8>>,
) {
    let end = tokio::select! {
        _ = &mut reader => LinkEnd::Reader,
        _ = &mut writer => LinkEnd::Writer,
        () = watch.closed() => LinkEnd::HostClosed,
    };
    let plan = teardown(end);
    for half in plan.abort {
        match half {
            Half::Reader => reader.abort(),
            Half::Writer => writer.abort(),
        }
    }
    // The socket closes when the guard drops; an aborted reader cancels its own read.
    if plan.close_socket {
        drop(socket);
    }
    drop(watch);
    tracing::debug!("rfcomm link closed");
}

/// Device to host, until EOF, a failed read or `rx` closing.
async fn read_loop(socket: StreamSocket, to_host: mpsc::Sender<Vec<u8>>) {
    loop {
        tokio::select! {
            () = to_host.closed() => break,
            read = read_chunk(&socket) => match read_outcome(read) {
                ReadOutcome::Data(bytes) => {
                    if to_host.send(bytes).await.is_err() {
                        break;
                    }
                }
                ReadOutcome::Eof | ReadOutcome::Failed => break,
            },
        }
    }
}

/// One partial read; the error is the HRESULT.
async fn read_chunk(socket: &StreamSocket) -> Result<Vec<u8>, u32> {
    let fail = |e: windows::core::Error| e.code().0.cast_unsigned();
    let chunk = u32::try_from(READ_CHUNK).map_err(|_| 0x8007_000E_u32)?;
    let buf = Buffer::Create(chunk).map_err(fail)?;
    // The `!Send` stream interface is dropped before the await; the operation is `Send`.
    let op = socket
        .InputStream()
        .and_then(|input| input.ReadAsync(&buf, chunk, InputStreamOptions::Partial));
    let done = awaited!(op).map_err(fail)?;
    let len = done.Length().map_err(fail)?;
    let mut bytes = vec![0u8; usize::try_from(len).map_err(|_| 0x8007_000E_u32)?];
    DataReader::FromBuffer(&done)
        .and_then(|r| r.ReadBytes(&mut bytes))
        .map_err(fail)?;
    Ok(bytes)
}

/// Host to device, until `tx` is dropped or a write fails. A failed write is never retried.
async fn write_loop(socket: StreamSocket, mut from_host: mpsc::Receiver<Vec<u8>>) {
    let Ok(writer) = socket
        .OutputStream()
        .and_then(|output| DataWriter::CreateDataWriter(&output))
    else {
        return;
    };
    while let Some(chunk) = from_host.recv().await {
        if writer.WriteBytes(&chunk).is_err() {
            break;
        }
        if awaited!(writer.StoreAsync()).is_err() {
            break;
        }
        if awaited!(writer.FlushAsync()).is_err() {
            break;
        }
    }
}
