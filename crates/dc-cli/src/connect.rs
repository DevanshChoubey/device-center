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
            let code = if matches!(e, ApiError::LinkNotConfirmed { .. }) {
                NOT_CONFIRMED
            } else {
                1
            };
            return Err(Failure::new(code, api_error(&s, &e)));
        }
    }
    Ok(0)
}
