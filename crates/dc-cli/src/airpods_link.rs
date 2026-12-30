//! `dcx airpods-link <device> on|off`: Device Center's own link to AirPods where the computer
//! talks to them itself (macOS), opened only after this.

use crate::app::App;
use crate::args::OnOff;
use crate::{Failure, api_error, find, render, say};

/// Chooses or drops the link and says what that means.
pub(crate) fn run(app: &App, query: &str, value: OnOff) -> Result<u8, Failure> {
    let s = find(app, query)?;
    app.manager
        .apple_link(&s.id, value.is_on())
        .wait()
        .map_err(|e| Failure::new(1, api_error(&s, &e)))?;
    say(&done(&render::device(&s), query, value.is_on()))?;
    Ok(0)
}

/// What is said once the choice is made.
fn done(device: &str, query: &str, on: bool) -> String {
    if on {
        format!(
            "{device}: on. AirPods on a Mac: new, and not tried by us. Device Center opens its own \
             link to the earbuds beside the one of macOS, while the app or dcx has them \
             connected. If your AirPods act strangely, turn this off: dcx airpods-link \
             \"{query}\" off"
        )
    } else {
        format!("{device}: off. Device Center opens no link to them.")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // provenance: behaviour defined here (owner's safeguard, 2026-12-30).
    #[test]
    fn turning_it_on_warns_and_says_how_to_turn_it_off() {
        let text = done("AirPods", "AirPods", true);
        assert!(text.contains("not tried by us"), "{text}");
        assert!(text.ends_with("dcx airpods-link \"AirPods\" off"), "{text}");
        assert!(done("AirPods", "AirPods", false).contains("off"));
    }
}
