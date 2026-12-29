//! The HID calls: the list of collections (`CfgMgr32`), what each declares (`HidD_*`, `HidP_*`), and reports.
//!
//! Every handle is opened for overlapped transfers, so that each has a time limit; a transfer that is not over by
//! then is cancelled and waited for, because Windows owns its memory until then ([`Transfer`]). Feature reports use
//! the requests behind `HidD_SetFeature` and `HidD_GetFeature` directly, for that limit and for the number of bytes
//! that came, which `HidD_GetFeature` does not tell.
//!
//! A [`FeatureLink`] has no right to read or write, and no call for it. A [`ReportLink`] exists only for a
//! collection of the maker's own. Not reached by tests (rule E5).

use std::ffi::c_void;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::time::Duration;

use windows::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_IDW, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW, CM_Get_Device_Interface_PropertyW, CM_Get_Parent,
    CM_LOCATE_DEVNODE_NORMAL, CM_Locate_DevNodeW, CONFIGRET, CR_BUFFER_SMALL, CR_SUCCESS,
    MAX_DEVICE_ID_LEN,
};
use windows::Win32::Devices::HumanInterfaceDevice::{
    GUID_DEVINTERFACE_HID, HIDD_ATTRIBUTES, HIDP_BUTTON_CAPS, HIDP_CAPS, HIDP_REPORT_TYPE,
    HIDP_STATUS_SUCCESS, HIDP_VALUE_CAPS, HidD_FlushQueue, HidD_FreePreparsedData,
    HidD_GetAttributes, HidD_GetPreparsedData, HidP_Feature, HidP_GetButtonCaps, HidP_GetCaps,
    HidP_GetValueCaps, HidP_Input, HidP_Output, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Devices::Properties::{
    DEVPKEY_Device_InstanceId, DEVPROP_TYPE_STRING, DEVPROPTYPE,
};
use windows::Win32::Foundation::{
    DEVPROPKEY, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, GENERIC_READ, GENERIC_WRITE, HANDLE,
    NTSTATUS, WAIT_FAILED, WAIT_OBJECT_0,
};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, ReadFile,
    WriteFile,
};
use windows::Win32::System::IO::{CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED};
use windows::Win32::System::Threading::{
    CreateEventW, WaitForMultipleObjects, WaitForSingleObject,
};
use windows::core::{Error, GUID, HRESULT, PCWSTR};

use crate::hid::{
    GET_FEATURE, GET_INPUT, HidCaps, HidCollection, HidFailure, HidIds, SET_FEATURE, SET_OUTPUT,
    device, feature_data, from_win32, padded, strings, wait_ms,
};

/// The interface class of HID collections.
static HID_CLASS: GUID = GUID_DEVINTERFACE_HID;
/// The property with the instance id of a collection.
static INSTANCE_ID: DEVPROPKEY = DEVPKEY_Device_InstanceId;
/// The longest wait for a feature or output report to go through. Linux allows a USB control transfer as long.
const TRANSFER: Duration = Duration::from_secs(5);
/// How often the list is read again when it grew while it was read.
const TRIES: usize = 5;
/// How far above a collection its USB device is looked for: the interface, the device, and what a driver adds.
const PARENTS: usize = 4;
/// The same for a controller on Bluetooth: Windows' driver for `XInput` can add one more.
pub(super) const MORE_PARENTS: usize = 6;

/// The Win32 code of an error, taken out of its `HRESULT` (`0x8007xxxx`).
fn failure(e: &Error) -> HidFailure {
    let code = e.code().0.cast_unsigned();
    from_win32(if code >> 16 == 0x8007 {
        code & 0xFFFF
    } else {
        code
    })
}

fn is(e: &Error, code: windows::Win32::Foundation::WIN32_ERROR) -> bool {
    e.code() == HRESULT::from_win32(code.0)
}

/// Why the last `HidD_*` call on this thread failed.
fn last() -> HidFailure {
    failure(&Error::from_thread())
}

fn listed(result: CONFIGRET) -> Result<(), HidFailure> {
    if result == CR_SUCCESS {
        Ok(())
    } else {
        Err(HidFailure::List(result.0))
    }
}

fn understood(status: NTSTATUS) -> Result<(), HidFailure> {
    if status == HIDP_STATUS_SUCCESS {
        Ok(())
    } else {
        Err(HidFailure::Win32(status.0.cast_unsigned()))
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

// ---- The list

/// The collections that are plugged in and whose ids are `wanted`, sorted by path. Each is opened for a moment,
/// without any right, to read what it declares, which Windows knows without asking the device. One that cannot be
/// read is left out.
///
/// # Errors
/// When Windows does not give the list.
pub fn hid_collections(wanted: &dyn Fn(HidIds) -> bool) -> Result<Vec<HidCollection>, HidFailure> {
    let mut found: Vec<HidCollection> = paths()?
        .into_iter()
        .filter(|path| HidIds::of_any_path(path).is_some_and(wanted))
        .filter_map(|path| collection(path).ok())
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

/// The paths of all collections that are plugged in.
pub(super) fn paths() -> Result<Vec<String>, HidFailure> {
    let mut result = CR_BUFFER_SMALL;
    for _ in 0..TRIES {
        let mut length = 0u32;
        // SAFETY: `length` is a live, writable `u32`; the class id is a constant; no device is named.
        listed(unsafe {
            CM_Get_Device_Interface_List_SizeW(
                &raw mut length,
                &raw const HID_CLASS,
                PCWSTR::null(),
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        })?;
        let mut list = vec![0u16; usize::try_from(length).unwrap_or(0).max(1)];
        // SAFETY: the binding passes the length of `list` with it; the rest is as above.
        result = unsafe {
            CM_Get_Device_Interface_ListW(
                &raw const HID_CLASS,
                PCWSTR::null(),
                &mut list,
                CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
            )
        };
        if result != CR_BUFFER_SMALL {
            listed(result)?;
            return Ok(strings(&list));
        }
    }
    listed(result).map(|()| Vec::new())
}

fn collection(path: String) -> Result<HidCollection, HidFailure> {
    let named = HidIds::of_any_path(&path).ok_or(HidFailure::Changed)?;
    let handle = open(&path, 0)?;
    let caps = inspect(&handle, named)?;
    let usb = device(&parents(&path)?, named).ok_or(HidFailure::Changed)?;
    Ok(HidCollection {
        path,
        ids: named,
        usb,
        caps,
    })
}

/// The instance ids of the devices above a collection, nearest first.
fn parents(path: &str) -> Result<Vec<String>, HidFailure> {
    Ok(nodes(path, PARENTS)?
        .into_iter()
        .skip(1)
        .filter_map(|(_, id)| id)
        .collect())
}

/// The device of a collection and those above it, `most` at most, nearest first, with their instance ids.
pub(super) fn nodes(path: &str, most: usize) -> Result<Vec<(u32, Option<String>)>, HidFailure> {
    let path = wide(path);
    let mut id = [0u16; MAX_DEVICE_ID_LEN as usize + 1];
    let mut size = u32::try_from(size_of_val(&id)).unwrap_or(0);
    let mut kind = DEVPROPTYPE(0);
    // SAFETY: `path` ends with a zero; `id` is writable for `size` bytes; `kind` and `size` are live and writable.
    listed(unsafe {
        CM_Get_Device_Interface_PropertyW(
            PCWSTR(path.as_ptr()),
            &raw const INSTANCE_ID,
            &raw mut kind,
            Some(id.as_mut_ptr().cast()),
            &raw mut size,
            0,
        )
    })?;
    if kind != DEVPROP_TYPE_STRING || id.last() != Some(&0) {
        return Err(HidFailure::Changed);
    }
    let mut node = 0u32;
    // SAFETY: `id` ends with a zero (checked above); `node` is a live, writable `u32`.
    listed(unsafe {
        CM_Locate_DevNodeW(&raw mut node, PCWSTR(id.as_ptr()), CM_LOCATE_DEVNODE_NORMAL)
    })?;
    let mut found = vec![(node, strings(&id).into_iter().next())];
    for _ in 0..most {
        let mut parent = 0u32;
        // SAFETY: `parent` is a live, writable `u32`; `node` came from the configuration manager.
        if unsafe { CM_Get_Parent(&raw mut parent, node, 0) } != CR_SUCCESS {
            break;
        }
        node = parent;
        let mut id = [0u16; MAX_DEVICE_ID_LEN as usize + 1];
        // SAFETY: the binding passes the length of `id` with it.
        listed(unsafe { CM_Get_Device_IDW(node, &mut id, 0) })?;
        found.push((node, strings(&id).into_iter().next()));
    }
    Ok(found)
}

// ---- One collection

/// What the collection at `path` of the device `named` declares. It is opened for a moment, without any right.
pub(super) fn declared(path: &str, named: HidIds) -> Result<HidCaps, HidFailure> {
    inspect(&open(path, 0)?, named)
}

/// Opens a path with `access` and nothing more; others may keep reading and writing.
fn open(path: &str, access: u32) -> Result<OwnedHandle, HidFailure> {
    let path = wide(path);
    // SAFETY: `path` ends with a zero and outlives the call; there are no security attributes and no template.
    let handle = unsafe {
        CreateFileW(
            PCWSTR(path.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_OVERLAPPED,
            None,
        )
    }
    .map_err(|e| failure(&e))?;
    // SAFETY: the call succeeded, so the handle is valid, and nothing else owns it.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.0) })
}

fn raw(handle: &OwnedHandle) -> HANDLE {
    HANDLE(handle.as_raw_handle())
}

/// Preparsed data, freed when this drops.
struct Preparsed(PHIDP_PREPARSED_DATA);

impl Drop for Preparsed {
    fn drop(&mut self) {
        // SAFETY: the data came from `HidD_GetPreparsedData` and are freed once.
        let _ignored = unsafe { HidD_FreePreparsedData(self.0) };
    }
}

/// What the collection behind an open handle declares, if it is of the device `named`.
fn inspect(handle: &OwnedHandle, named: HidIds) -> Result<HidCaps, HidFailure> {
    let mut attributes = HIDD_ATTRIBUTES {
        Size: u32::try_from(size_of::<HIDD_ATTRIBUTES>()).unwrap_or(0),
        ..Default::default()
    };
    // SAFETY: the handle is open; `attributes` is live, writable and says its size.
    if !unsafe { HidD_GetAttributes(raw(handle), &raw mut attributes) } {
        return Err(last());
    }
    if (attributes.VendorID, attributes.ProductID) != (named.vendor, named.product) {
        return Err(HidFailure::Changed);
    }
    let mut data = PHIDP_PREPARSED_DATA::default();
    // SAFETY: the handle is open; `data` is live and writable, and freed by its guard.
    if !unsafe { HidD_GetPreparsedData(raw(handle), &raw mut data) } {
        return Err(last());
    }
    let data = Preparsed(data);
    let mut caps = HIDP_CAPS::default();
    // SAFETY: the data are valid while the guard lives; `caps` is live and writable.
    understood(unsafe { HidP_GetCaps(data.0, &raw mut caps) })?;
    let mut usages = Vec::new();
    let input = (caps.NumberInputButtonCaps, caps.NumberInputValueCaps);
    let output = (caps.NumberOutputButtonCaps, caps.NumberOutputValueCaps);
    let feature = (caps.NumberFeatureButtonCaps, caps.NumberFeatureValueCaps);
    numbers(&data, HidP_Input, input, &mut usages)?;
    let output_numbers = numbers(&data, HidP_Output, output, &mut usages)?;
    let feature_numbers = numbers(&data, HidP_Feature, feature, &mut usages)?;
    Ok(HidCaps {
        page: caps.UsagePage,
        usage: caps.Usage,
        input: caps.InputReportByteLength.into(),
        output: caps.OutputReportByteLength.into(),
        feature: caps.FeatureReportByteLength.into(),
        output_numbers,
        feature_numbers,
        usages,
        version: Some(attributes.VersionNumber),
    })
}

/// The numbers of the reports of one kind, sorted, each once. What is in them goes to `usages`.
fn numbers(
    data: &Preparsed,
    kind: HIDP_REPORT_TYPE,
    (mut buttons, mut values): (u16, u16),
    usages: &mut Vec<(u16, u16, u16)>,
) -> Result<Vec<u8>, HidFailure> {
    let mut found = Vec::new();
    if buttons > 0 {
        let mut caps = vec![HIDP_BUTTON_CAPS::default(); buttons.into()];
        // SAFETY: `caps` has room for `buttons` entries; the data are valid while the guard lives.
        understood(unsafe {
            HidP_GetButtonCaps(kind, caps.as_mut_ptr(), &raw mut buttons, data.0)
        })?;
        for cap in caps.iter().take(buttons.into()) {
            found.push(cap.ReportID);
            // SAFETY: Windows filled the entry. `Range` and `NotRange` are both 16-bit numbers that start with the usage, which `NotRange` follows with a
            // reserved one.
            let range = unsafe { cap.Anonymous.Range };
            let (first, last) = (range.UsageMin, range.UsageMax);
            usages.push((cap.UsagePage, first, if cap.IsRange { last } else { first }));
        }
    }
    if values > 0 {
        let mut caps = vec![HIDP_VALUE_CAPS::default(); values.into()];
        // SAFETY: `caps` has room for `values` entries; the data are valid while the guard lives.
        understood(unsafe { HidP_GetValueCaps(kind, caps.as_mut_ptr(), &raw mut values, data.0) })?;
        for cap in caps.iter().take(values.into()) {
            found.push(cap.ReportID);
            // SAFETY: as above.
            let range = unsafe { cap.Anonymous.Range };
            let (first, last) = (range.UsageMin, range.UsageMax);
            usages.push((cap.UsagePage, first, if cap.IsRange { last } else { first }));
        }
    }
    found.sort_unstable();
    found.dedup();
    Ok(found)
}

/// Opens a listed collection with `access`, if it still is what was listed.
fn reopen(listed: &HidCollection, access: u32) -> Result<OwnedHandle, HidFailure> {
    let handle = open(&listed.path, access)?;
    if inspect(&handle, listed.ids)? == listed.caps {
        Ok(handle)
    } else {
        Err(HidFailure::Changed)
    }
}

// ---- Transfers

/// What Windows writes to while a transfer runs. In a box, so that it stays where it is.
struct Memory {
    overlapped: OVERLAPPED,
    buffer: Vec<u8>,
}

/// A transfer that was started. Dropping it cancels it and waits until Windows has let go of its memory.
struct Transfer<'a> {
    handle: &'a OwnedHandle,
    event: OwnedHandle,
    memory: Box<Memory>,
    running: bool,
}

impl<'a> Transfer<'a> {
    /// Starts one with `start`, which gets the handle and the memory and makes the one call.
    fn start(
        handle: &'a OwnedHandle,
        buffer: Vec<u8>,
        start: impl FnOnce(HANDLE, &mut Memory) -> windows::core::Result<()>,
    ) -> Result<Self, HidFailure> {
        // SAFETY: no attributes and no name; the event is reset by hand and starts unset.
        let event =
            unsafe { CreateEventW(None, true, false, PCWSTR::null()) }.map_err(|e| failure(&e))?;
        // SAFETY: the call succeeded, so the handle is valid, and nothing else owns it.
        let event = unsafe { OwnedHandle::from_raw_handle(event.0) };
        let overlapped = OVERLAPPED {
            hEvent: raw(&event),
            ..Default::default()
        };
        let mut transfer = Self {
            handle,
            event,
            memory: Box::new(Memory { overlapped, buffer }),
            running: false,
        };
        match start(raw(handle), &mut transfer.memory) {
            Ok(()) => {}
            Err(e) if is(&e, ERROR_IO_PENDING) => {}
            Err(e) => return Err(failure(&e)),
        }
        transfer.running = true;
        Ok(transfer)
    }

    /// Waits at most `limit`; then the buffer and how much of it was moved, or `None` when the time was up.
    fn wait(self, limit: Duration) -> Result<Option<(Vec<u8>, usize)>, HidFailure> {
        // SAFETY: the event is open while `self` lives.
        if unsafe { WaitForSingleObject(raw(&self.event), wait_ms(limit)) } == WAIT_FAILED {
            return Err(last());
        }
        self.finish()
    }

    /// Ends it now. One that is over in spite of that still counts.
    fn finish(mut self) -> Result<Option<(Vec<u8>, usize)>, HidFailure> {
        // SAFETY: the event is open while `self` lives.
        let over = unsafe { WaitForSingleObject(raw(&self.event), 0) } == WAIT_OBJECT_0;
        match self.end(!over) {
            Ok(count) => {
                let count = usize::try_from(count).unwrap_or(usize::MAX);
                Ok(Some((std::mem::take(&mut self.memory.buffer), count)))
            }
            Err(e) if !over && is(&e, ERROR_OPERATION_ABORTED) => Ok(None),
            Err(e) => Err(failure(&e)),
        }
    }

    /// Waits until Windows is done with the memory, and cancels the transfer first if asked to.
    fn end(&mut self, cancel: bool) -> windows::core::Result<u32> {
        if cancel {
            // SAFETY: the handle is open and the memory is the one of this transfer. That there is nothing left to
            // cancel is fine: the result below tells.
            let _ignored =
                unsafe { CancelIoEx(raw(self.handle), Some(&raw const self.memory.overlapped)) };
        }
        let mut count = 0u32;
        // SAFETY: the transfer was started on this handle with this memory; `count` is live and writable.
        let result = unsafe {
            GetOverlappedResult(
                raw(self.handle),
                &raw const self.memory.overlapped,
                &raw mut count,
                true,
            )
        };
        self.running = false;
        result.map(|()| count)
    }
}

impl Drop for Transfer<'_> {
    fn drop(&mut self) {
        if self.running {
            let _ignored = self.end(true);
        }
    }
}

/// Sends the request `code` with `buffer`, and gives back the buffer and how much of it Windows filled.
fn request(
    handle: &OwnedHandle,
    code: u32,
    buffer: Vec<u8>,
) -> Result<(Vec<u8>, usize), HidFailure> {
    let length = u32::try_from(buffer.len()).map_err(|_| HidFailure::WrongLength)?;
    let start = |handle: HANDLE, memory: &mut Memory| {
        let bytes: *mut c_void = memory.buffer.as_mut_ptr().cast();
        let (input, output) = if code == SET_FEATURE || code == SET_OUTPUT {
            ((Some(bytes.cast_const()), length), (None, 0))
        } else {
            ((None, 0), (Some(bytes), length))
        };
        // SAFETY: the buffer has `length` bytes, and both it and `overlapped` stay in place until the transfer is
        // over, which `Transfer` waits for.
        unsafe {
            DeviceIoControl(
                handle,
                code,
                input.0,
                input.1,
                output.0,
                output.1,
                None,
                Some(&raw mut memory.overlapped),
            )
        }
    };
    Transfer::start(handle, buffer, start)?
        .wait(TRANSFER)?
        .ok_or(HidFailure::TimedOut)
}

/// A collection open for its feature reports only, without the right to read or write.
#[derive(Debug)]
pub struct FeatureLink {
    handle: OwnedHandle,
    length: usize,
}

impl FeatureLink {
    /// Opens a listed collection.
    ///
    /// # Errors
    /// [`HidFailure`]; [`HidFailure::Changed`] when it is not what was listed.
    pub fn open(listed: &HidCollection) -> Result<Self, HidFailure> {
        Ok(Self {
            handle: reopen(listed, 0)?,
            length: listed.caps.feature,
        })
    }

    /// Sends a feature report, which starts with its number.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn set(&self, report: &[u8]) -> Result<(), HidFailure> {
        let report = padded(report, self.length).ok_or(HidFailure::WrongLength)?;
        request(&self.handle, SET_FEATURE, report).map(|_| ())
    }

    /// Asks for the feature report without number, and gives its data.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn get(&self) -> Result<Vec<u8>, HidFailure> {
        let (report, count) = request(&self.handle, GET_FEATURE, vec![0; self.length])?;
        Ok(feature_data(&report, count))
    }
}

impl FeatureLink {
    /// Asks for the feature report `number`, which is not 0, and gives it with its number in front.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn get_numbered(&self, number: u8) -> Result<Vec<u8>, HidFailure> {
        let mut report = vec![0; self.length];
        if let Some(first) = report.first_mut() {
            *first = number;
        }
        let (mut report, count) = request(&self.handle, GET_FEATURE, report)?;
        report.truncate(count);
        Ok(report)
    }
}

/// A collection of the maker's own, open for its output and input reports.
#[derive(Debug)]
pub struct ReportLink {
    handle: OwnedHandle,
    input: usize,
    output: usize,
}

impl ReportLink {
    /// Opens a listed collection.
    ///
    /// # Errors
    /// [`HidFailure`]; [`HidFailure::NotTheMakersOwn`] for any other collection, which is not opened at all, and
    /// [`HidFailure::Changed`] when it is not what was listed.
    pub fn open(listed: &HidCollection) -> Result<Self, HidFailure> {
        if !listed.caps.is_the_makers_own() {
            return Err(HidFailure::NotTheMakersOwn);
        }
        Self::open_listed(listed)
    }

    /// The same for a collection that the caller knows by name and has looked at: 0001:0000, "undefined", with nothing in it that is typed or moved.
    ///
    /// # Errors
    /// As [`Self::open`], for any other usage.
    pub fn open_undefined(listed: &HidCollection) -> Result<Self, HidFailure> {
        if (listed.caps.page, listed.caps.usage) != (0x01, 0x00) {
            return Err(HidFailure::NotTheMakersOwn);
        }
        Self::open_listed(listed)
    }

    /// Opens a game controller to listen to what it sends anyway. The right to write is not asked for, so nothing can be sent.
    ///
    /// # Errors
    /// As [`Self::open`], for anything that is not a joystick or a gamepad.
    pub fn listen(listed: &HidCollection) -> Result<Self, HidFailure> {
        if !crate::pads::is_for_games(&listed.caps) {
            return Err(HidFailure::NotTheMakersOwn);
        }
        drop(reopen(listed, 0)?);
        Ok(Self {
            handle: reopen(listed, GENERIC_READ.0)?,
            input: listed.caps.input,
            output: 0,
        })
    }

    fn open_listed(listed: &HidCollection) -> Result<Self, HidFailure> {
        // Looked at first without the right to read: the path could lead to another collection by now.
        drop(reopen(listed, 0)?);
        Ok(Self {
            handle: reopen(listed, GENERIC_READ.0 | GENERIC_WRITE.0)?,
            input: listed.caps.input,
            output: listed.caps.output,
        })
    }

    /// Sends an output report, which starts with its number.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn write(&self, report: &[u8]) -> Result<(), HidFailure> {
        let report = padded(report, self.output).ok_or(HidFailure::WrongLength)?;
        let start = |handle: HANDLE, memory: &mut Memory| {
            // SAFETY: the buffer and `overlapped` stay in place until the transfer is over, which `Transfer` waits
            // for; the binding passes the buffer's length.
            unsafe {
                WriteFile(
                    handle,
                    Some(&memory.buffer),
                    None,
                    Some(&raw mut memory.overlapped),
                )
            }
        };
        // How much was moved is not compared: whether the byte for the number counts depends on the report.
        Transfer::start(&self.handle, report, start)?
            .wait(TRANSFER)?
            .map(|_| ())
            .ok_or(HidFailure::TimedOut)
    }

    /// Sends an output report, which starts with its number, as a request to the device and not through its pipe. Some devices take it
    /// only this way.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn set(&self, report: &[u8]) -> Result<(), HidFailure> {
        let report = padded(report, self.output).ok_or(HidFailure::WrongLength)?;
        request(&self.handle, SET_OUTPUT, report).map(|_| ())
    }

    /// Asks for the input report `number`, and gives it with its number in front.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn input(&self, number: u8) -> Result<Vec<u8>, HidFailure> {
        let mut buffer = vec![0; self.input];
        *buffer.first_mut().ok_or(HidFailure::WrongLength)? = number;
        let (mut report, count) = request(&self.handle, GET_INPUT, buffer)?;
        report.truncate(count);
        Ok(report)
    }

    /// Drops the input reports that came before now.
    ///
    /// # Errors
    /// [`HidFailure`].
    pub fn forget_old(&self) -> Result<(), HidFailure> {
        // SAFETY: the handle is open.
        if unsafe { HidD_FlushQueue(raw(&self.handle)) } {
            Ok(())
        } else {
            Err(last())
        }
    }

    fn read(&self) -> Result<Transfer<'_>, HidFailure> {
        let start = |handle: HANDLE, memory: &mut Memory| {
            // SAFETY: as for `write`.
            unsafe {
                ReadFile(
                    handle,
                    Some(&mut memory.buffer),
                    None,
                    Some(&raw mut memory.overlapped),
                )
            }
        };
        Transfer::start(&self.handle, vec![0; self.input], start)
    }
}

/// The input reports that came first on any of `links`, waiting at most `limit`. Each starts with its number, 0 when
/// there is none, and can have zeros at the end. Usually one; none when the time was up; more when several links had
/// one at once.
///
/// # Errors
/// [`HidFailure`].
pub fn next_reports(links: &[ReportLink], limit: Duration) -> Result<Vec<Vec<u8>>, HidFailure> {
    let reads = links
        .iter()
        .filter(|l| l.input > 0)
        .map(ReportLink::read)
        .collect::<Result<Vec<_>, _>>()?;
    if reads.is_empty() {
        return Ok(Vec::new());
    }
    let events: Vec<HANDLE> = reads.iter().map(|r| raw(&r.event)).collect();
    // SAFETY: the events are open while `reads` lives. (More than 64 make the call fail, no worse.)
    if unsafe { WaitForMultipleObjects(&events, false, wait_ms(limit)) } == WAIT_FAILED {
        return Err(last());
    }
    let mut reports = Vec::new();
    for read in reads {
        if let Some((mut report, count)) = read.finish()? {
            report.truncate(count);
            reports.push(report);
        }
    }
    reports.retain(|r| !r.is_empty());
    Ok(reports)
}
