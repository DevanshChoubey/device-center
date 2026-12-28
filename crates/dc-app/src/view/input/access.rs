//! What a person can do about a keyboard that Linux does not let Device Center open (design/mock/access.js, approved 2026-12-27 by the
//! coordinator, under the owner's delegation): a rule to read, copy and install. Device Center never installs it.

use dc_api::input_devices::{Access, InputSnapshot};

use super::{Banner, InputGroup, InputPage, InputRow, name};
use crate::route::InputSub;

/// The title of the page, and of the row that leads to it.
pub const ALLOW: &str = "Allow it for this keyboard";
/// The title over the row.
pub const ACCESS: &str = "Access";
/// The button.
pub const COPY: &str = "Copy the rule";
/// After it.
pub const COPIED: &str = "Copied. Paste it into the file of step 1.";
/// The title over the steps.
pub const HOW: &str = "How to install it";

/// The page of the rule.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessPage {
    /// What it costs.
    pub price: Banner,
    /// The title over the rule.
    pub title: String,
    /// The rule.
    pub rule: String,
    /// The steps: title and line.
    pub steps: Vec<(&'static str, String)>,
    /// The footnote.
    pub footnote: String,
}

/// The page of the rule for `s`; `None` where there is none.
#[must_use]
pub fn access_page(s: &InputSnapshot) -> Option<AccessPage> {
    let Access::Rule(rule) = s.access()? else {
        return None;
    };
    let (title, text) = rule.price();
    Some(AccessPage {
        price: Banner {
            warn: true,
            title: title.to_owned(),
            text: text.to_owned(),
        },
        title: format!("The rule for {}", name(s)),
        rule: rule.text()?,
        steps: vec![
            ("Make this file, with the rule in it", rule.file()),
            (
                "Run this in a terminal",
                "sudo udevadm control --reload".to_owned(),
            ),
            (
                "Unplug the keyboard and plug it in again",
                "The page of the keyboard then opens its settings by itself. If it doesn't, check the name of the file and that all three \
                 lines are in it, then do steps 2 and 3 again."
                    .to_owned(),
            ),
            (
                "To undo it",
                "Delete the file, then do steps 2 and 3 again.".to_owned(),
            ),
        ],
        footnote: format!(
            "Device Center never installs it. {} It counts for every keyboard with the numbers {}. We have not tried it on a real keyboard.",
            if rule.shows_what_is_typed() {
                "The rule opens the connection for the settings, which also says how deep each key is."
            } else {
                "The rule opens only the connection for the settings, not the one for what you type."
            },
            rule.ids()
        ),
    })
}

/// The page of the device while it cannot be opened: the way to the rule, or why there is none. `None` where no rule would help.
pub(super) fn instead(s: &InputSnapshot) -> Option<InputPage> {
    let row = match s.access()? {
        Access::Rule(_) => InputRow::Open {
            title: ALLOW.to_owned(),
            sub: "A rule for Linux that you copy and install yourself".to_owned(),
            page: InputSub::Access,
        },
        Access::No(why) => InputRow::Said {
            title: "It can't be allowed here",
            sub: why.reason(),
        },
    };
    Some(InputPage::Groups {
        groups: vec![InputGroup {
            title: ACCESS,
            rows: vec![row],
            note: None,
        }],
        footnote: String::new(),
    })
}

/// The banner of such a keyboard: title and text.
pub(super) fn banner(access: &Access) -> (String, String) {
    let typed = matches!(access, Access::Rule(rule) if rule.shows_what_is_typed());
    let text = if typed {
        "Device Center does not change that by itself: every program you run could then see how deep each key is pressed, and so what you type."
    } else {
        "Device Center does not change that by itself: every program you run could then change the keys of the keyboard."
    };
    (
        "Linux does not let Device Center open this keyboard.".to_owned(),
        text.to_owned(),
    )
}
