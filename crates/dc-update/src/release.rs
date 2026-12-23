//! The latest published release of this repository, and where its files are.

use std::sync::atomic::AtomicBool;
use std::time::Duration;

use crate::Version;
use crate::http::{Http, NetError, fetch};

/// The one repository asked.
pub const REPOSITORY: &str = "DevanshChoubey/device-center";
const LATEST: &str = "https://api.github.com/repos/DevanshChoubey/device-center/releases/latest";
const MAX_ANSWER: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(30);

/// Why the latest release is not known.
#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    /// The request failed.
    #[error(transparent)]
    Net(#[from] NetError),
    /// The answer is not a release list this version understands.
    #[error("GitHub's answer was not understood")]
    Answer,
}

/// The version of the latest published release; `None` for a draft or a pre-release, which are
/// ignored.
///
/// # Errors
/// [`CheckError`].
pub fn latest(http: &dyn Http, cancel: &AtomicBool) -> Result<Option<Version>, CheckError> {
    let body = fetch(http, LATEST, MAX_ANSWER, TIMEOUT, cancel)?;
    let answer: serde_json::Value =
        serde_json::from_slice(&body).map_err(|_| CheckError::Answer)?;
    let flag = |name: &str| answer.get(name).and_then(serde_json::Value::as_bool);
    match (flag("draft"), flag("prerelease")) {
        (Some(false), Some(false)) => {}
        (Some(_), Some(_)) => return Ok(None),
        (None, _) | (_, None) => return Err(CheckError::Answer),
    }
    answer
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .and_then(Version::from_tag)
        .map(Some)
        .ok_or(CheckError::Answer)
}

/// The page of the release, for a person to read. Built here, never taken from an answer.
#[must_use]
pub fn page(version: Version) -> String {
    format!("https://github.com/{REPOSITORY}/releases/tag/v{version}")
}

/// Where a file of the release is downloaded from. Built here, never taken from an answer.
#[must_use]
pub(crate) fn file_url(version: Version, name: &str) -> String {
    format!("https://github.com/{REPOSITORY}/releases/download/v{version}/{name}")
}
