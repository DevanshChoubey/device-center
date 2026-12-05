//! The named pipe's security: this process's user and logon session, an instance whose access
//! list is the SDDL [`crate::pipe::access_for`] built, and the user of the process at the other
//! end of a pipe. Every `unsafe` block holds one call and says why it is sound; handles are
//! owned (`OwnedHandle`) and memory the system hands out is freed by [`Local`].

use std::ffi::c_void;
use std::io;
use std::os::windows::io::{
    AsRawHandle as _, BorrowedHandle, FromRawHandle as _, IntoRawHandle as _, OwnedHandle,
};

use tokio::net::windows::named_pipe::NamedPipeServer;
use windows::Win32::Foundation::{HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{
    GetTokenInformation, PSECURITY_DESCRIPTOR, PSID, SECURITY_ATTRIBUTES, SID_AND_ATTRIBUTES,
    TOKEN_GROUPS, TOKEN_INFORMATION_CLASS, TOKEN_QUERY, TOKEN_USER, TokenGroups, TokenUser,
};
use windows::Win32::Storage::FileSystem::{
    FILE_FLAG_FIRST_PIPE_INSTANCE, FILE_FLAG_OVERLAPPED, PIPE_ACCESS_DUPLEX,
};
use windows::Win32::System::Pipes::{
    CreateNamedPipeW, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId, PIPE_READMODE_BYTE,
    PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
};
use windows::Win32::System::SystemServices::SE_GROUP_LOGON_ID;
use windows::Win32::System::Threading::{
    GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::core::{HSTRING, PWSTR};

/// Each direction's buffer: the largest message (64 KiB) fits.
const BUFFER: u32 = 64 * 1024;

/// Memory the system allocated with `LocalAlloc`, freed when this drops.
struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: the pointer came from a call that hands its result to the caller to free
            // with `LocalFree`, and this guard frees it once.
            let _ignored = unsafe { LocalFree(Some(HLOCAL(self.0))) };
        }
    }
}

/// This process's user and logon-session SID strings.
pub(crate) fn current_sids() -> io::Result<(String, String)> {
    // SAFETY: a pseudo handle that needs no closing; it is only passed on below.
    let process = unsafe { GetCurrentProcess() };
    let token = token_of(process)?;
    Ok((user_of_token(&token)?, logon_of_token(&token)?))
}

/// The query token of `process`.
fn token_of(process: HANDLE) -> io::Result<OwnedHandle> {
    let mut token = HANDLE::default();
    // SAFETY: `process` is a valid process handle for this call, and `token` is a live out
    // pointer.
    unsafe { OpenProcessToken(process, TOKEN_QUERY, &raw mut token) }.map_err(io::Error::from)?;
    // SAFETY: the call succeeded, so `token` is a handle this process owns and closes once.
    Ok(unsafe { OwnedHandle::from_raw_handle(token.0) })
}

/// `class` of `token`, in a buffer aligned for the structures it holds.
fn token_information(token: &OwnedHandle, class: TOKEN_INFORMATION_CLASS) -> io::Result<Vec<u64>> {
    let handle = HANDLE(token.as_raw_handle());
    let mut needed = 0_u32;
    // SAFETY: asks only for the size (no buffer, length 0); `needed` is a live out pointer. It
    // fails with "insufficient buffer" by design, which is why the result is not checked.
    let _size_only = unsafe { GetTokenInformation(handle, class, None, 0, &raw mut needed) };
    let words = usize::try_from(needed).unwrap_or(0).div_ceil(8);
    if words == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut buffer = vec![0_u64; words];
    let length =
        u32::try_from(words.saturating_mul(8)).map_err(|_| io::Error::other("too long"))?;
    // SAFETY: the buffer is live, writable and `length` bytes long; `needed` is a live out
    // pointer.
    unsafe {
        GetTokenInformation(
            handle,
            class,
            Some(buffer.as_mut_ptr().cast()),
            length,
            &raw mut needed,
        )
    }
    .map_err(io::Error::from)?;
    Ok(buffer)
}

/// The user SID string of `token`.
fn user_of_token(token: &OwnedHandle) -> io::Result<String> {
    let buffer = token_information(token, TokenUser)?;
    // SAFETY: `TokenUser` filled the buffer with a `TOKEN_USER`, which the u64 buffer aligns.
    let user = unsafe { &*buffer.as_ptr().cast::<TOKEN_USER>() };
    // The SID points into `buffer`, which lives until this returns.
    sid_string(user.User.Sid)
}

/// The logon-session SID string of `token`: the group marked `SE_GROUP_LOGON_ID`.
fn logon_of_token(token: &OwnedHandle) -> io::Result<String> {
    let buffer = token_information(token, TokenGroups)?;
    let groups = buffer.as_ptr().cast::<TOKEN_GROUPS>();
    // SAFETY: `TokenGroups` filled the buffer with a `TOKEN_GROUPS`, which the u64 buffer aligns.
    let count = unsafe { (*groups).GroupCount };
    // SAFETY: as above; the address of the first entry, derived from the buffer's own pointer.
    let first = unsafe { (&raw const (*groups).Groups).cast::<SID_AND_ATTRIBUTES>() };
    let count = usize::try_from(count).map_err(|_| io::Error::other("too many groups"))?;
    // SAFETY: the system wrote `count` entries from `first` on, all inside the buffer, which
    // lives (unchanged) as long as the slice.
    let all = unsafe { std::slice::from_raw_parts(first, count) };
    let logon = SE_GROUP_LOGON_ID.cast_unsigned();
    let group = all
        .iter()
        .find(|g| g.Attributes & logon == logon)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "no logon session"))?;
    sid_string(group.Sid)
}

/// `sid` as a string (`S-1-…`).
fn sid_string(sid: PSID) -> io::Result<String> {
    let mut text = PWSTR::null();
    // SAFETY: `sid` points to a valid SID that outlives the call; `text` is a live out pointer.
    unsafe { ConvertSidToStringSidW(sid, &raw mut text) }.map_err(io::Error::from)?;
    let _free = Local(text.0.cast());
    // SAFETY: the call succeeded, so `text` is a NUL-terminated string, freed only after this.
    unsafe { text.to_string() }.map_err(|_| io::Error::other("a SID that is not UTF-16"))
}

/// An instance of the pipe `name` with the access list `sddl`, remote clients refused,
/// overlapped (as tokio needs). With `first`, fails when the pipe exists.
pub(crate) fn create_instance(name: &str, sddl: &str, first: bool) -> io::Result<OwnedHandle> {
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    let sddl = HSTRING::from(sddl);
    // SAFETY: `sddl` is a NUL-terminated string that outlives the call; `descriptor` is a live
    // out pointer; the size is not wanted.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            &sddl,
            SDDL_REVISION_1,
            &raw mut descriptor,
            None,
        )
    }
    .map_err(io::Error::from)?;
    let _free = Local(descriptor.0);
    let attributes = SECURITY_ATTRIBUTES {
        nLength: u32::try_from(size_of::<SECURITY_ATTRIBUTES>()).unwrap_or(u32::MAX),
        lpSecurityDescriptor: descriptor.0,
        bInheritHandle: false.into(),
    };
    let mut open = PIPE_ACCESS_DUPLEX | FILE_FLAG_OVERLAPPED;
    if first {
        open |= FILE_FLAG_FIRST_PIPE_INSTANCE;
    }
    let mode = PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS;
    let name = HSTRING::from(name);
    // SAFETY: `name` is NUL-terminated and `attributes` (with the descriptor `_free` keeps
    // alive) is valid for the call; the handle returned is checked before it is used.
    let pipe = unsafe {
        CreateNamedPipeW(
            &name,
            open,
            mode,
            PIPE_UNLIMITED_INSTANCES,
            BUFFER,
            BUFFER,
            0,
            Some(&raw const attributes),
        )
    };
    if pipe.is_invalid() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a new handle this process owns and closes once.
    Ok(unsafe { OwnedHandle::from_raw_handle(pipe.0) })
}

/// Hands the instance to the current tokio runtime.
pub(crate) fn serve(instance: OwnedHandle) -> io::Result<NamedPipeServer> {
    // SAFETY: an open, overlapped pipe-server handle whose ownership passes to tokio, which
    // closes it (also when registering fails).
    unsafe { NamedPipeServer::from_raw_handle(instance.into_raw_handle()) }
}

/// The user SID string of the client process of `pipe`.
pub(crate) fn client_user(pipe: BorrowedHandle<'_>) -> io::Result<String> {
    let mut process = 0_u32;
    // SAFETY: `pipe` is a live pipe handle; `process` is a live out pointer.
    unsafe { GetNamedPipeClientProcessId(HANDLE(pipe.as_raw_handle()), &raw mut process) }
        .map_err(io::Error::from)?;
    user_of_process(process)
}

/// The user SID string of the server process of `pipe`.
pub(crate) fn server_user(pipe: BorrowedHandle<'_>) -> io::Result<String> {
    user_of_process(server_process(pipe)?)
}

/// The id of the server process of `pipe`.
pub(crate) fn server_process(pipe: BorrowedHandle<'_>) -> io::Result<u32> {
    let mut process = 0_u32;
    // SAFETY: `pipe` is a live pipe handle; `process` is a live out pointer.
    unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &raw mut process) }
        .map_err(io::Error::from)?;
    Ok(process)
}

/// The user SID string of the process `id`.
fn user_of_process(id: u32) -> io::Result<String> {
    // SAFETY: opens the process for queries only; the handle is checked and owned below.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, id) }
        .map_err(io::Error::from)?;
    // SAFETY: the call succeeded, so `process` is a handle this process owns and closes once.
    let process = unsafe { OwnedHandle::from_raw_handle(process.0) };
    let token = token_of(HANDLE(process.as_raw_handle()))?;
    user_of_token(&token)
}
