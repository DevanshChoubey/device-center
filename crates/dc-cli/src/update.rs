//! `dcx update check`: whether there is a newer version. It asks GitHub once, only when run:
//! `dcx` never checks by itself (`docs/updates.md`).

use std::io::Write as _;

use dc_api::update::{Answer, Version};
use serde_json::json;

use crate::{Failure, USAGE};

/// What a build without the `update` feature says.
#[cfg(not(feature = "update"))]
const NOT_BUILT: &str = "This build of dcx cannot check for updates. Updates come from where you \
                         got it.";

/// Asks GitHub and prints the answer. A replay uses no network.
pub(crate) fn check(as_json: bool, replayed: bool) -> Result<u8, Failure> {
    if replayed {
        return Err(Failure::new(USAGE, "A replay uses no network."));
    }
    let Some(current) = Version::parse(env!("CARGO_PKG_VERSION")) else {
        return Err(Failure::new(1, "This build has no version to compare."));
    };
    let answer = ask()?;
    let line = if as_json {
        as_json_line(current, answer)
    } else {
        text(current, answer)
    };
    writeln!(std::io::stdout().lock(), "{line}")?;
    Ok(0)
}

#[cfg(feature = "update")]
fn ask() -> Result<Answer, Failure> {
    dc_api::update::ask_github().map_err(|e| Failure::new(1, format!("Could not check: {e}.")))
}

#[cfg(not(feature = "update"))]
fn ask() -> Result<Answer, Failure> {
    Err(Failure::new(1, NOT_BUILT))
}

/// The newer version, if the latest release is one.
fn newer(current: Version, answer: Answer) -> Option<Version> {
    match answer {
        Answer::Latest(latest) => latest.filter(|v| *v > current),
        Answer::Managed => None,
    }
}

fn text(current: Version, answer: Answer) -> String {
    match (answer, newer(current, answer)) {
        (Answer::Managed, _) => "Updates come from your software centre.".to_owned(),
        (_, Some(v)) => format!(
            "Device Center {v} is available (this is {current}).\n{}",
            dc_api::update::page(v)
        ),
        (_, None) => format!("Device Center {current} is up to date."),
    }
}

fn as_json_line(current: Version, answer: Answer) -> String {
    let newer = newer(current, answer);
    let latest = match answer {
        Answer::Latest(latest) => latest,
        Answer::Managed => None,
    };
    json!({
        "format": 1,
        "current": current.to_string(),
        "managed": answer == Answer::Managed,
        "latest": latest.map(|v| v.to_string()),
        "newer": newer.is_some(),
        "page": newer.map(dc_api::update::page),
    })
    .to_string()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, reason = "test helpers may panic")]

    use super::*;

    fn v(text: &str) -> Version {
        Version::parse(text).unwrap()
    }

    // derived-doc: docs/json.md "Updates".
    #[test]
    fn the_json_says_whether_there_is_a_newer_version() {
        let parsed = |answer| -> serde_json::Value {
            serde_json::from_str(&as_json_line(v("0.1.20"), answer)).unwrap()
        };
        assert_eq!(
            parsed(Answer::Latest(Some(v("0.1.21")))),
            json!({"format": 1, "current": "0.1.20", "managed": false, "latest": "0.1.21",
                "newer": true,
                "page": "https://github.com/DevanshChoubey/device-center/releases/tag/v0.1.21"})
        );
        assert_eq!(
            parsed(Answer::Latest(Some(v("0.1.9")))),
            json!({"format": 1, "current": "0.1.20", "managed": false, "latest": "0.1.9",
                "newer": false, "page": null})
        );
        assert_eq!(
            parsed(Answer::Managed),
            json!({"format": 1, "current": "0.1.20", "managed": true, "latest": null,
                "newer": false, "page": null})
        );
    }

    #[test]
    fn the_words_name_the_version_and_where_to_get_it() {
        let words = text(v("0.1.20"), Answer::Latest(Some(v("0.2.0"))));
        assert!(words.starts_with("Device Center 0.2.0 is available (this is 0.1.20)."));
        assert!(words.ends_with("/releases/tag/v0.2.0"));
        for same in [Some(v("0.1.20")), None] {
            assert_eq!(
                text(v("0.1.20"), Answer::Latest(same)),
                "Device Center 0.1.20 is up to date."
            );
        }
        assert_eq!(
            text(v("0.1.20"), Answer::Managed),
            "Updates come from your software centre."
        );
    }

    #[test]
    fn a_replay_asks_nothing() {
        let refused = check(false, true).map_err(|f| (f.code, f.message));
        assert_eq!(
            refused,
            Err((USAGE, "A replay uses no network.".to_owned()))
        );
    }
}
