//! The one connection this program makes: HTTPS GET to GitHub. [`Http`] is the seam the tests
//! replace; [`fetch`] keeps every request, and every redirect, on GitHub's own hosts and under a
//! size limit.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The hosts a request may go to: the API, the release page, and the two hosts GitHub serves
/// release files from.
pub const HOSTS: [&str; 4] = [
    "api.github.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
];
/// What the requests call themselves. No version, system or id.
pub const USER_AGENT: &str = "device-center";
const MAX_REDIRECTS: u8 = 5;
const CHUNK: usize = 64 * 1024;

/// One answer, before any redirect is followed.
pub struct Reply {
    /// The HTTP status.
    pub status: u16,
    /// The `Location` header of a redirect.
    pub location: Option<String>,
    /// The body.
    pub body: Box<dyn Read>,
}

/// One HTTPS GET that follows no redirect. It sends [`USER_AGENT`] and nothing about the user,
/// the machine or a device.
pub trait Http: Send {
    /// Gets `url`, giving up after `timeout` (the whole request, body included).
    ///
    /// # Errors
    /// [`NetError::Transport`] when no answer came.
    fn get(&self, url: &str, timeout: Duration) -> Result<Reply, NetError>;
}

/// Why a request gave nothing.
#[derive(Debug, thiserror::Error)]
pub enum NetError {
    /// No connection, no answer, or a broken one.
    #[error("GitHub could not be reached: {0}")]
    Transport(String),
    /// Not HTTPS to one of [`HOSTS`].
    #[error("refused an address that is not GitHub's")]
    Host,
    /// An answer other than the file.
    #[error("GitHub answered {0}")]
    Status(u16),
    /// Too many redirects, or one with no address.
    #[error("GitHub redirected too often or to nowhere")]
    Redirect,
    /// Longer than the limit for this file.
    #[error("the answer is longer than it may be")]
    TooLarge,
    /// The user turned the check off while it ran.
    #[error("stopped")]
    Cancelled,
}

/// Whether `url` is `https://` to one of [`HOSTS`], with no user name and no port.
#[must_use]
pub fn allowed(url: &str) -> bool {
    let Some(rest) = url.strip_prefix("https://") else {
        return false;
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    HOSTS.contains(&host)
}

/// The body of `url`, at most `max` bytes.
///
/// # Errors
/// [`NetError`].
pub(crate) fn fetch(
    http: &dyn Http,
    url: &str,
    max: usize,
    timeout: Duration,
    cancel: &AtomicBool,
) -> Result<Vec<u8>, NetError> {
    let mut url = url.to_owned();
    for _ in 0..=MAX_REDIRECTS {
        if cancel.load(Ordering::Relaxed) {
            return Err(NetError::Cancelled);
        }
        if !allowed(&url) {
            return Err(NetError::Host);
        }
        let reply = http.get(&url, timeout)?;
        match reply.status {
            200 => return read(reply.body, max, cancel),
            301 | 302 | 303 | 307 | 308 => url = reply.location.ok_or(NetError::Redirect)?,
            other => return Err(NetError::Status(other)),
        }
    }
    Err(NetError::Redirect)
}

fn read(mut body: Box<dyn Read>, max: usize, cancel: &AtomicBool) -> Result<Vec<u8>, NetError> {
    let mut out = Vec::new();
    let mut chunk = vec![0; CHUNK];
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(NetError::Cancelled);
        }
        let n = body
            .read(&mut chunk)
            .map_err(|e| NetError::Transport(e.to_string()))?;
        if n == 0 {
            return Ok(out);
        }
        out.extend_from_slice(chunk.get(..n).unwrap_or_default());
        if out.len() > max {
            return Err(NetError::TooLarge);
        }
    }
}

#[cfg(feature = "network")]
pub use client::GitHub;

#[cfg(feature = "network")]
mod client {
    use std::time::Duration;

    use ureq::Agent;
    use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

    use super::{Http, NetError, Reply, USER_AGENT};

    /// The HTTPS client: rustls on Linux, the system's TLS on Windows and macOS, the system's
    /// certificates on all. A proxy set in the environment is used.
    pub struct GitHub(Agent);

    impl Default for GitHub {
        fn default() -> Self {
            let config = Agent::config_builder()
                .https_only(true)
                .http_status_as_error(false)
                .max_redirects(0)
                .max_redirects_will_error(false)
                .user_agent(USER_AGENT)
                .tls_config(tls())
                .build();
            Self(config.new_agent())
        }
    }

    #[cfg(target_os = "linux")]
    #[expect(
        deprecated,
        reason = "the other provider, aws-lc-rs, needs CMake and does not cross-check (rule D10)"
    )]
    fn tls() -> TlsConfig {
        TlsConfig::builder()
            .provider(TlsProvider::Rustls)
            .unversioned_rustls_crypto_provider(std::sync::Arc::new(
                rustls::crypto::ring::default_provider(),
            ))
            .root_certs(RootCerts::PlatformVerifier)
            .build()
    }

    #[cfg(not(target_os = "linux"))]
    fn tls() -> TlsConfig {
        TlsConfig::builder()
            .provider(TlsProvider::NativeTls)
            .root_certs(RootCerts::PlatformVerifier)
            .build()
    }

    impl Http for GitHub {
        fn get(&self, url: &str, timeout: Duration) -> Result<Reply, NetError> {
            let response = self
                .0
                .get(url)
                .config()
                .timeout_global(Some(timeout))
                .build()
                .call()
                .map_err(|e| NetError::Transport(e.to_string()))?;
            let status = response.status().as_u16();
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .map(str::to_owned);
            Ok(Reply {
                status,
                location,
                body: Box::new(response.into_body().into_reader()),
            })
        }
    }
}
