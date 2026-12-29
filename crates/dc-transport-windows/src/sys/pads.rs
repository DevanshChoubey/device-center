//! Game controllers: which are there, what Windows knows of their battery, and the four places of `XInput`.
//!
//! Nothing here asks for what is pressed: of `XInput` only the battery and the ids of a place are read. `XInput` is found
//! when it is first needed, so that a Windows without it still starts the program. Not reached by tests (rule E5).

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Devices::DeviceAndDriverInstallation::{CM_Get_DevNode_PropertyW, CR_SUCCESS};
use windows::Win32::Devices::Properties::{DEVPROP_TYPE_BOOLEAN, DEVPROP_TYPE_BYTE, DEVPROPTYPE};
use windows::Win32::Foundation::{DEVPROPKEY, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{GUID, PCSTR, s, w};

use super::hid::{MORE_PARENTS, declared, nodes, paths};
use crate::hid::{HidFailure, HidIds};
use crate::pads::{BATTERY, IS_CONNECTED, RawPad, Slot, address_of, device_of, ids_of};

/// The game controllers that Windows lists and whose ids are `wanted`, and the collections of their makers' own beside
/// them. What cannot be read is left out. Asks the controllers nothing.
///
/// # Errors
/// When Windows does not give the list.
pub fn pads(wanted: &dyn Fn(HidIds) -> bool) -> Result<Vec<RawPad>, HidFailure> {
    let mut found: Vec<RawPad> = paths()?
        .into_iter()
        .filter_map(|p| pad(p, wanted))
        .collect();
    found.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(found)
}

fn pad(path: String, wanted: &dyn Fn(HidIds) -> bool) -> Option<RawPad> {
    let (ids, link) = ids_of(&path)?;
    if !wanted(ids) {
        return None;
    }
    let caps = declared(&path, ids).ok()?;
    let nodes = nodes(&path, MORE_PARENTS).ok()?;
    let above: Vec<String> = nodes
        .iter()
        .skip(1)
        .filter_map(|(_, id)| id.clone())
        .collect();
    let byte = |(key, kind)| {
        nodes
            .iter()
            .find_map(|(node, _)| property(*node, key, kind))
    };
    Some(RawPad {
        ids,
        link,
        device: device_of(&above)?,
        address: address_of(&above),
        connected: byte((IS_CONNECTED, DEVPROP_TYPE_BOOLEAN)).map(|b| b != 0),
        battery: byte((BATTERY, DEVPROP_TYPE_BYTE)),
        caps,
        path,
    })
}

/// A property of one byte of a device, if it has it.
fn property(node: u32, key: (u128, u32), kind: DEVPROPTYPE) -> Option<u8> {
    let key = DEVPROPKEY {
        fmtid: GUID::from_u128(key.0),
        pid: key.1,
    };
    let mut found = DEVPROPTYPE(0);
    let mut value = 0u8;
    let mut size = 1u32;
    // SAFETY: `node` came from the configuration manager; `found`, `value` (one byte, as `size` says) and `size` are live
    // and writable.
    let result = unsafe {
        CM_Get_DevNode_PropertyW(
            node,
            &raw const key,
            &raw mut found,
            Some(&raw mut value),
            &raw mut size,
            0,
        )
    };
    (result == CR_SUCCESS && found == kind && size == 1).then_some(value)
}

/// `XINPUT_BATTERY_INFORMATION`.
#[repr(C)]
#[derive(Default)]
struct Battery {
    kind: u8,
    level: u8,
}

/// `XINPUT_CAPABILITIES` (20 bytes), and the ids after it. The function that fills it is number 108 of the library and
/// in no header.
///
/// derived-upstream (read 2026-12-28): libsdl-org/SDL d5392244 `src/core/windows/SDL_xinput.h`
/// (`SDL_XINPUT_CAPABILITIES_EX`) and `SDL_xinput.c`; `DillanCidral/Joule` 0c6d1ffc `Interop/XInputNative.cs`.
#[repr(C, align(4))]
#[derive(Default)]
struct Capabilities {
    plain: [u8; 20],
    vendor: u16,
    product: u16,
    version: u16,
    unknown: u16,
    more: u32,
}

type GetBattery = unsafe extern "system" fn(u32, u8, *mut Battery) -> u32;
type GetCapabilities = unsafe extern "system" fn(u32, u32, u32, *mut Capabilities) -> u32;

#[derive(Clone, Copy)]
struct Library {
    battery: GetBattery,
    capabilities: Option<GetCapabilities>,
}

fn library() -> Option<Library> {
    static FOUND: OnceLock<Option<Library>> = OnceLock::new();
    *FOUND.get_or_init(|| {
        // SAFETY: a constant name, and only the system's own directory is looked in. It is never unloaded.
        let module: HMODULE =
            unsafe { LoadLibraryExW(w!("xinput1_4.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) }
                .ok()?;
        // SAFETY: the module is loaded; the name is a constant that ends with a zero.
        let battery = unsafe { GetProcAddress(module, s!("XInputGetBatteryInformation")) }?;
        // SAFETY: a number below 0x10000 stands for the place of a function (`MAKEINTRESOURCE`), not for an address.
        let capabilities =
            unsafe { GetProcAddress(module, PCSTR(std::ptr::without_provenance(108))) };
        Some(Library {
            // SAFETY: this is the signature in xinput.h: DWORD, BYTE, XINPUT_BATTERY_INFORMATION*.
            battery: unsafe {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, GetBattery>(battery)
            },
            capabilities: capabilities.map(|f| {
                // SAFETY: the signature that the sources at `Capabilities` use for number 108.
                unsafe {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, GetCapabilities>(f)
                }
            }),
        })
    })
}

/// The places of `XInput` that have a controller. Empty on a Windows without `XInput`.
#[must_use]
pub fn slots() -> Vec<Slot> {
    /// `BATTERY_DEVTYPE_GAMEPAD`.
    const GAMEPAD: u8 = 0;
    let Some(library) = library() else {
        return Vec::new();
    };
    (0u8..4)
        .filter_map(|place| {
            let mut battery = Battery::default();
            // SAFETY: `battery` is live and writable, and laid out as the header has it.
            let result = unsafe { (library.battery)(place.into(), GAMEPAD, &raw mut battery) };
            (result == 0).then(|| Slot {
                place,
                ids: library.capabilities.and_then(|f| slot_ids(f, place)),
                kind: battery.kind,
                level: battery.level,
            })
        })
        .collect()
}

fn slot_ids(capabilities: GetCapabilities, place: u8) -> Option<(u16, u16)> {
    let mut found = Capabilities::default();
    // SAFETY: `found` is live and writable and as large as the sources say. The first argument must be 1.
    let result = unsafe { capabilities(1, place.into(), 0, &raw mut found) };
    (result == 0 && found.vendor != 0).then_some((found.vendor, found.product))
}

const _: () = assert!(size_of::<Capabilities>() == 32 && size_of::<*const c_void>() >= 4);
