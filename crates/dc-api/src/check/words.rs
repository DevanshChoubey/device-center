//! The plain words of a report.

use std::fmt::Write as _;
use std::time::Duration;

use dc_core::steps::{LinkEnd, RecordFrom, SystemCall};
use dc_transport::{LinkProfile, TransportError};

use crate::DeviceSnapshot;
use crate::manager::Kind;

/// The family a device belongs to, in words; never from its name.
pub(crate) fn maker(kind: Kind) -> &'static str {
    match kind {
        Kind::NotRecognised => "not one this app knows",
        Kind::NotIdentifiedYet => "not known yet: the system has not read what the device is",
        Kind::NeedsModalias => "a known maker, but the system has not said which model",
        Kind::SonyV2 { .. } => "Sony (newer models)",
        Kind::SonyV1 { .. } => "Sony (older models)",
        Kind::Galaxy(..) | Kind::GalaxyBudsOn => "Samsung Galaxy Buds",
        Kind::Pixel(_) => "Google Pixel Buds",
        Kind::Nothing { .. } => "Nothing and CMF",
        Kind::Soundcore(..) => "Soundcore",
        Kind::MaybeSoundcore(..) => "perhaps Soundcore, by its name",
        Kind::Bose(_) => "Bose",
        Kind::Gfps(_) => "Google Fast Pair",
        Kind::Oppo { .. } => "OnePlus, OPPO and realme",
        Kind::Cambridge | Kind::CambridgeConnect(_) | Kind::CambridgeOther(_) => "Cambridge Audio",
        Kind::Xiaomi => "Xiaomi and Redmi",
        Kind::Sennheiser | Kind::SennheiserOlder(_) => "Sennheiser",
        Kind::Airpods(_) => "AirPods and Beats",
        Kind::Edifier | Kind::EdifierModel(_) => "Edifier",
        Kind::Vivo(..) | Kind::VivoListed(_) => "vivo and iQOO",
        Kind::Earbuds(..) => {
            "SOUNDPEATS, TRUEFREE, EarFun, 1MORE, Technics, Moondrop, Motorola, Baseus, Haylou, Shokz, Skullcandy, QCY and TOZO"
        }
        Kind::Jbl { .. } => "JBL",
        Kind::Huawei(_) => "Huawei and Honor",
        Kind::Jabra(..) => "Jabra",
    }
}

/// The model `snapshot` names. A family whose model comes from the device stands there under the
/// family's name until it is known, which is no model.
pub(crate) fn named_model(snapshot: &DeviceSnapshot) -> Option<&'static str> {
    let families = [
        dc_protocol::oppo::models::FAMILY_LABEL,
        crate::xiaomi::FAMILY_LABEL,
        crate::sennheiser::FAMILY_LABEL,
        crate::vivo::FAMILY_LABEL,
        crate::jabra::FAMILY_LABEL,
        crate::edifier::FAMILY_LABEL,
    ];
    snapshot.model.filter(|model| !families.contains(model))
}

/// `1.24 s`, or `2 min 5 s` for what was long ago.
pub(crate) fn seconds(time: Duration) -> String {
    let whole = time.as_secs();
    if whole >= 60 {
        let (minutes, rest) = (whole / 60, whole % 60);
        return format!("{minutes} min {rest} s");
    }
    format!("{whole}.{:02} s", time.subsec_millis() / 10)
}

/// The service a link is opened to. Its number is the maker's, the same on every such device.
pub(crate) fn service(profile: LinkProfile) -> String {
    match profile {
        LinkProfile::Rfcomm { service } => format!("serial service {}", uuid(service.0)),
        LinkProfile::L2cap { psm } => format!("packet channel {psm}"),
        LinkProfile::Gatt { notify, .. } | LinkProfile::GattNamed { notify, .. } => {
            format!("low energy service {}", uuid(notify.0))
        }
    }
}

fn uuid(bytes: [u8; 16]) -> String {
    let mut out = String::with_capacity(36);
    for (i, byte) in bytes.iter().enumerate() {
        if matches!(i, 4 | 6 | 8 | 10) {
            out.push('-');
        }
        let _ = write!(out, "{byte:02x}");
    }
    out
}

pub(crate) fn record_from(from: RecordFrom) -> &'static str {
    match from {
        RecordFrom::Cache => "the number was one this computer had kept, not asked fresh",
        RecordFrom::Device => "the number was asked fresh from the device",
        RecordFrom::NotSaid => "the system looks the number up itself and does not say from where",
    }
}

pub(crate) fn call(call: SystemCall) -> &'static str {
    match call {
        SystemCall::ReadRecord => "reading the channel number",
        SystemCall::AskDevice => "asking the device for its services",
        SystemCall::Open => "opening the channel",
        SystemCall::Read => "reading from the channel",
        SystemCall::Write => "writing to the channel",
    }
}

pub(crate) fn end(end: LinkEnd) -> &'static str {
    match end {
        LinkEnd::ByDevice => "the device closed it, or the system did for it",
        LinkEnd::ByApp => "this app closed it",
        LinkEnd::ReadFailed => "reading from it failed",
        LinkEnd::WriteFailed => "writing to it failed",
        LinkEnd::TooFast => "the device sent faster than the app could read",
    }
}

/// Why a channel did not open. A system's own text can hold a path or an address, so it is not
/// repeated: its code is among the steps.
pub(crate) fn failure(error: &TransportError) -> &'static str {
    match error {
        TransportError::AdapterMissing => "the computer has no Bluetooth adapter",
        TransportError::ServiceGone => "the computer's Bluetooth service is not running",
        TransportError::AdapterOff => "Bluetooth is switched off",
        TransportError::NotPaired => "the system says that the device is not paired",
        TransportError::NotConnected => "the system says that the device is not connected",
        TransportError::ProfileBusy => "another app, or the system, is using the channel",
        TransportError::HeldBySystem => "the computer's own Bluetooth service is using the channel",
        TransportError::ConnectionRefused => "the device refused it",
        TransportError::Timeout => "no answer in time",
        TransportError::ServiceNotFound => "the device does not have the service",
        TransportError::NotOnThisPlatform => "this system cannot do it",
        TransportError::Os(_) => "the system reported an error",
        TransportError::Unsupported { reason } => reason,
        TransportError::PermissionDenied => "the system did not allow it",
    }
}

/// `1 question`, `2 questions`.
pub(crate) fn count(n: usize, one: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {one}s")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_are_short_to_read() {
        assert_eq!(seconds(Duration::from_millis(1240)), "1.24 s");
        assert_eq!(seconds(Duration::from_millis(5)), "0.00 s");
        assert_eq!(seconds(Duration::from_secs(125)), "2 min 5 s");
    }

    #[test]
    fn a_service_is_written_as_its_number() {
        let service = dc_protocol::model::OPPO_UUID;
        // derived-upstream: BudsLink opoBuds/opoBudsConfig.js, c7d169b (the family's service).
        assert_eq!(
            super::service(LinkProfile::Rfcomm { service }),
            "serial service 0000079a-d102-11e1-9b23-00025b00a5a5"
        );
    }

    #[test]
    fn the_systems_own_text_is_not_repeated() {
        let error = TransportError::Os("/org/bluez/dev_02_00_00_00_00_01".to_owned());
        assert_eq!(failure(&error), "the system reported an error");
    }
}
