//! `dcx connect` and `dcx disconnect`. Neither asks for confirmation: the device stays paired and
//! either can be undone with the other.

use dc_api::{ApiError, LinkChange};

use crate::app::App;
use crate::{Failure, NOT_CONFIRMED, api_error, find, render, say};

/// Connects (or disconnects) the device `query` names and waits for the system to report it.
pub(crate) fn change(app: &App, query: &str, connect: bool) -> Result<u8, Failure> {
    let s = find(app, query)?;
    let device = render::device(&s);
    let (doing, done, ticket) = if connect {
        ("Connecting", "connected", app.manager.connect(&s.id))
    } else {
        (
            "Disconnecting",
            "disconnected",
            app.manager.disconnect(&s.id),
        )
    };
    say(&format!("{doing} {device}…"))?;
    match ticket.wait() {
        Ok(LinkChange::Changed) => say(&format!("{device} is {done}."))?,
        Ok(LinkChange::Already) => say(&format!("{device} was already {done}."))?,
        Err(e) => {
            return Err(Failure::new(exit_code(&e), api_error(&s, &e)));
        }
    }
    Ok(0)
}

fn exit_code(e: &ApiError) -> u8 {
    if matches!(e, ApiError::LinkNotConfirmed { .. }) {
        NOT_CONFIRMED
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use dc_api::DeviceSnapshot;
    use dc_core::DeviceId;

    use super::*;

    // Our wording and exit codes: a replayed system always confirms, so they are pinned here.
    #[test]
    fn a_change_that_did_not_happen_says_why() {
        let name = Some("Studio Cans".to_owned());
        let s = DeviceSnapshot::not_connected(DeviceId::from_bytes([1; 16]), name, None, None);
        let device = render::device(&s);
        let failed = ApiError::ConnectFailed;
        assert_eq!(exit_code(&failed), 1);
        assert_eq!(
            api_error(&s, &failed),
            format!(
                "Could not connect to {device}. It may be switched off, out of range or busy with \
                 another device. device-center cannot tell which."
            )
        );
        let unconfirmed = ApiError::LinkNotConfirmed { connected: false };
        assert_eq!(exit_code(&unconfirmed), 3);
        assert_eq!(
            api_error(&s, &unconfirmed),
            format!("The system did not report {device} disconnected in time. Check `dcx list`.")
        );
        assert_eq!(
            api_error(&s, &ApiError::BluetoothOff),
            format!(
                "Bluetooth is off, so {device} was not changed. Turn Bluetooth on and try again."
            )
        );
        assert_eq!(exit_code(&ApiError::PermissionDenied), 1);
        assert_eq!(
            api_error(&s, &ApiError::PermissionDenied),
            format!(
                "{device} was not changed: device-center is not allowed to use Bluetooth; allow \
                 it in the system's privacy settings. If this stays after you fix it, switch the \
                 headphones off and on to try again."
            )
        );
        assert_eq!(
            api_error(&s, &ApiError::NoBluetoothAdapter),
            format!(
                "No Bluetooth adapter was found on this computer, so {device} was not changed."
            )
        );
    }
}
