//! The desktop's file chooser (`org.freedesktop.portal.FileChooser`), for importing a profile and for an action that opens a
//! file.
//! No dialog of our own and no new dependency.

use std::collections::HashMap;
use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt as _;
use std::path::PathBuf;

use zbus::{OwnedVariant, Variant};

use crate::DesktopError;
use crate::bus::{Connection, Proxy, Which};

const DESTINATION: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";
const CHOOSER: &str = "org.freedesktop.portal.FileChooser";
const REQUEST: &str = "org.freedesktop.portal.Request";

fn refused(e: impl std::fmt::Display) -> DesktopError {
    DesktopError::Refused(e.to_string())
}

/// Asks for one file and waits until the user answers. `Ok(None)`: closed without one.
pub(crate) fn choose_file(title: &str) -> Result<Option<PathBuf>, DesktopError> {
    let bus =
        Connection::open(Which::Session, None).map_err(|e| DesktopError::NoBus(e.to_string()))?;
    let token = format!("dc_file{}", std::process::id());
    let sender = bus
        .unique_name()
        .map(|n| n.trim_start_matches(':').replace('.', "_"))
        .ok_or_else(|| DesktopError::NoBus("no name on the session bus".to_owned()))?;
    // Listened for before the call, on the path the token names, so it cannot be missed.
    let request = format!("{PATH}/request/{sender}/{token}");
    let mut responses = Proxy::new(&bus, DESTINATION, request, REQUEST)
        .and_then(|p| p.signal("Response"))
        .map_err(refused)?;
    let options = HashMap::from([("handle_token", Variant::from(token.as_str()))]);
    Proxy::new(&bus, DESTINATION, PATH.to_owned(), CHOOSER)
        .and_then(|p| p.call_method("OpenFile", &("", title, options)))
        .map_err(refused)?;
    let message = responses
        .next()
        .ok_or_else(|| refused("the file chooser did not answer"))?;
    let (code, results) = message
        .body()
        .deserialize::<(u32, HashMap<String, OwnedVariant>)>()
        .map_err(refused)?;
    match code {
        0 => {
            let uris = results
                .get("uris")
                .and_then(|v| v.try_clone().ok())
                .and_then(|v| Vec::<String>::try_from(v).ok())
                .unwrap_or_default();
            uris.first()
                .map(|uri| path_of(uri).ok_or_else(|| refused("not a file on this computer")))
                .transpose()
        }
        1 => Ok(None),
        other => Err(refused(format!("the file chooser ended with code {other}"))),
    }
}

/// The path a `file://` URI names; `None` for any other URI or a bad escape.
fn path_of(uri: &str) -> Option<PathBuf> {
    let path = uri.strip_prefix("file://")?;
    if !path.starts_with('/') {
        return None;
    }
    let mut bytes = path.bytes();
    let mut out = Vec::new();
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let digit = |b: Option<u8>| char::from(b?).to_digit(16);
            let (high, low) = (digit(bytes.next())?, digit(bytes.next())?);
            let byte = high.checked_mul(16)?.checked_add(low)?;
            out.push(u8::try_from(byte).ok()?);
        } else {
            out.push(b);
        }
    }
    Some(PathBuf::from(OsString::from_vec(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // derived-doc: RFC 8089 (the file URI scheme) and RFC 3986 2.1 (percent-encoding); 0x20 is
    // the space and C3 A9 the UTF-8 bytes of U+00E9.
    #[test]
    fn a_file_uri_names_its_path() {
        assert_eq!(
            path_of("file:///home/u/My%20Caf%C3%A9.txt"),
            Some(PathBuf::from("/home/u/My Caf\u{e9}.txt"))
        );
        assert_eq!(path_of("https://example.org/a.txt"), None);
        assert_eq!(path_of("file://host/a.txt"), None);
        assert_eq!(path_of("file:///a%2"), None);
    }
}
