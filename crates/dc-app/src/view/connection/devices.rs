//! The Connection page's "Connected devices" and "Address" groups (design/mock/index.html
//! `pageFConn`, `PL_LINE`, New features 6, approved 2026-12-05; gap G123, approved by the
//! coordinator 2026-12-06). Pure: the device's snapshot, and the address the user asked to see.
//!
//! The hosts are named as the device reports them; none is ever tagged "This computer", which
//! cannot be known (G123 (b), rule A1). The list is the device's: Device Center only reads it.
//! A list kept from an earlier link is drawn under the sub page's "values from" banner
//! (`screens::sub`, G40 (h)), never as current.

use std::fmt;

use dc_api::{BluetoothAddress, DeviceSnapshot, lists_paired_hosts};
use dc_core::{Brand, LinkState, ReadError, Reading};

use crate::view::add::TagKind;
use crate::view::device::{display_name, model_label};
use crate::view::skeleton::reading_in_flight;
use crate::view::sony_touch::HELD;
use crate::view::time::Now;

/// The group's title, and the title of its one row when there is no list.
pub const GROUP: &str = "Connected devices";
/// `devices-model`: the row's title on a model whose list Device Center does not read.
pub const TWO_DEVICES: &str = "Connect to two devices";
/// `devices-nc`.
pub const NOT_CONNECTED: &str = "Not connected, so the list is not known.";
/// `devices-busy`.
pub const BUSY: &str = "Another app is using the device's control channel.";
/// `devices-sony-model`.
pub const NOT_ON_MODEL: &str = "Device Center does not read the list on this model.";
/// `devices-unnamed`: a host whose name is empty.
pub const UNNAMED: &str = "Unnamed device";
/// `devices`: the group's footnote under a list.
pub const NOTE: &str = "The list comes from the headphones. Device Center only reads it. Connect or disconnect the others from those devices.";
/// [`NOTE`] of earbuds.
pub const NOTE_EARBUDS: &str = "The list comes from the earbuds. Device Center only reads it. Connect or disconnect the others from those devices.";
/// A host playing audio to the device.
pub const PLAYING: &str = "Playing";
/// A host connected to the device.
pub const CONNECTED: &str = "Connected";
/// A host the device is paired with and not connected to.
pub const HOST_NOT_CONNECTED: &str = "Not connected";
/// `devices-reading`: the width of the value's skeleton block (`skValueRow(…, 120)`).
pub const READING_WIDTH: f32 = 120.0;

/// The "Address" group's title.
pub const ADDRESS_GROUP: &str = "Address";
/// Its row's title.
pub const ADDRESS: &str = "Bluetooth address";
/// The value while hidden.
pub const HIDDEN: &str = "Hidden";
/// The line while hidden.
pub const HIDDEN_SUB: &str = "Shown only on request";
/// The line while shown (`address-shown`).
pub const SHOWN_SUB: &str =
    "Hidden again when you leave this page. Device Center never writes it to its log.";
/// The button that shows it.
pub const SHOW: &str = "Show";
/// Its accessible name.
pub const SHOW_NAME: &str = "Show the Bluetooth address";
/// The button that hides it again.
pub const HIDE: &str = "Hide";

/// One host of the list, as the device reports it.
#[derive(Clone, PartialEq, Eq)]
pub struct HostRow {
    /// The name the device reports, or [`UNNAMED`].
    pub name: String,
    /// Playing, Connected or Not connected.
    pub tag: &'static str,
    /// Green for a connected host, plain for the others.
    pub kind: TagKind,
}

impl fmt::Debug for HostRow {
    // A host's name is personal (rule D7): Debug prints only its state.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("HostRow")
            .field("name", &"<redacted>")
            .field("tag", &self.tag)
            .field("kind", &self.kind)
            .finish()
    }
}

/// The "Connected devices" group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DevicesGroup {
    /// `devices-model`: "Connect to two devices", this line and a dash.
    NotOnModel(String),
    /// `devices-reading`: the row's value is a skeleton.
    Reading,
    /// One "Connected devices" row with this line and a dash.
    Dash(String),
    /// The hosts, in the device's order, with the footnote.
    List(Vec<HostRow>),
}

/// The "Address" group.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressRow {
    /// "Hidden", with "Show".
    Hidden,
    /// The address the user asked to see, with "Hide". Its Debug is masked.
    Shown(BluetoothAddress),
}

/// The two groups of one Connection page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicesPage {
    /// The "Connected devices" group.
    pub devices: DevicesGroup,
    /// The "Address" group.
    pub address: AddressRow,
}

/// The page of `device` at `now`, with the address the user asked to see, if any.
pub fn devices_page(
    device: &DeviceSnapshot,
    now: &Now,
    shown: Option<BluetoothAddress>,
) -> DevicesPage {
    DevicesPage {
        devices: devices_group(device, now),
        address: shown.map_or(AddressRow::Hidden, AddressRow::Shown),
    }
}

/// The "Connected devices" group of `device` at `now`.
pub fn devices_group(device: &DeviceSnapshot, now: &Now) -> DevicesGroup {
    match device.brand {
        // Sony reports its list; a device whose model is not recognised says so through it.
        Some(Brand::Sony) | None => hosts(device, now),
        // Device Center reads no other brand's list (the mock's `peers`; G123 (d)).
        Some(
            Brand::Samsung
            | Brand::Google
            | Brand::Nothing
            | Brand::Soundcore
            | Brand::Bose
            | Brand::OnePlus
            | Brand::Realme
            | Brand::CambridgeAudio
            | Brand::Xiaomi
            | Brand::Sennheiser
            | Brand::Apple
            | Brand::Edifier
            | Brand::Oppo
            | Brand::Dizo
            | Brand::Vivo
            | Brand::Soundpeats
            | Brand::Truefree
            | Brand::Earfun
            | Brand::OneMore
            | Brand::Technics
            | Brand::Moondrop
            | Brand::Motorola
            | Brand::Baseus
            | Brand::Haylou
            | Brand::Qcy
            | Brand::Tozo
            | Brand::Shokz
            | Brand::Skullcandy
            | Brand::Iqoo
            | Brand::Huawei
            | Brand::Honor
            | Brand::Jbl
            | Brand::Jabra,
        ) => DevicesGroup::NotOnModel(format!(
            "Device Center cannot change this on {}.",
            model_label(device)
        )),
    }
}

/// A device that reports its list (G123 (a)).
fn hosts(device: &DeviceSnapshot, now: &Now) -> DevicesGroup {
    let connected = match device.link {
        LinkState::Connected { .. } => true,
        LinkState::Connecting
        | LinkState::Reconnecting { .. }
        | LinkState::Lost { .. }
        | LinkState::NotConnected { .. } => false,
    };
    if !connected {
        return DevicesGroup::Dash(NOT_CONNECTED.to_owned());
    }
    let name = display_name(device);
    match &device.paired_hosts {
        Reading::Value { value, .. } if value.is_empty() => {
            DevicesGroup::Dash(format!("{name} reported an empty list."))
        }
        Reading::Value { value, .. } => DevicesGroup::List(
            value
                .iter()
                .map(|h| {
                    let (tag, kind) = match (h.playing, h.connected) {
                        (true, _) => (PLAYING, TagKind::Ok),
                        (false, true) => (CONNECTED, TagKind::Ok),
                        (false, false) => (HOST_NOT_CONNECTED, TagKind::Plain),
                    };
                    let shown = h.name.trim();
                    HostRow {
                        name: if shown.is_empty() { UNNAMED } else { shown }.to_owned(),
                        tag,
                        kind,
                    }
                })
                .collect(),
        ),
        // The model table says whether the model has the list; the reason text is never read
        // (ruling of the coordinator 2026-12-06). A model the table does not know is never
        // guessed to lack it.
        Reading::Unsupported { .. } => match device.model.and_then(lists_paired_hosts) {
            Some(false) => DevicesGroup::Dash(NOT_ON_MODEL.to_owned()),
            Some(true) | None => DevicesGroup::Dash(format!("{name} did not report this list.")),
        },
        Reading::Error(error) => match error {
            // A skeleton only while the read is in flight (rule A1, `view::skeleton`); past the
            // session's reply wait the device has not answered.
            ReadError::NotReadYet if reading_in_flight(device, &device.paired_hosts, now) => {
                DevicesGroup::Reading
            }
            ReadError::NotReadYet | ReadError::NoReply | ReadError::LinkDropped => {
                DevicesGroup::Dash(format!("{name} did not answer."))
            }
            ReadError::ControlChannelBusy => DevicesGroup::Dash(BUSY.to_owned()),
            ReadError::HeldBySystem => DevicesGroup::Dash(HELD.to_owned()),
            ReadError::ConnectionRefused => {
                DevicesGroup::Dash(format!("{name} refused the connection."))
            }
            ReadError::InvalidValue { .. } | ReadError::NotReported => {
                DevicesGroup::Dash(format!("{name} sent a list Device Center could not read."))
            }
            ReadError::FeatureNotOnModel | ReadError::ModelNotRecognised => {
                DevicesGroup::Dash(NOT_ON_MODEL.to_owned())
            }
            ReadError::NotConnected => DevicesGroup::Dash(NOT_CONNECTED.to_owned()),
        },
    }
}

#[cfg(test)]
mod tests;
