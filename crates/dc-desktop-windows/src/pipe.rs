//! The named pipe of the local connection between `dcx` and the running app, on Windows: its
//! name, who may open it, its instances, and the user at the other end (rule D6: no network).
//!
//! The pipe's access list holds one entry, read and write for this logon session; the default
//! one lets Everyone read, so it is never used. Remote clients are refused. The `unsafe` calls
//! are in `sys/security.rs` (rule B1); this is their safe surface. The SDDL and the name are
//! pure and tested on every target; the calls run in `dc-api`'s Windows tests.

#[cfg(windows)]
use std::io;

/// Who may open the pipe, as SDDL: one entry allowing read and write to the logon session
/// `logon_sid`, protected from inherited entries; nothing else. `None` when `logon_sid` is not a
/// SID string.
#[must_use]
pub fn access_for(logon_sid: &str) -> Option<String> {
    is_sid(logon_sid).then(|| format!("D:P(A;;GRGW;;;{logon_sid})"))
}

/// The pipe's name for the user `user_sid`. `scope`, empty in the app, keeps tests apart.
/// `None` when `user_sid` is not a SID string or `scope` is not plain letters, digits and `-`.
#[must_use]
pub fn name_for(user_sid: &str, scope: &str) -> Option<String> {
    let plain = scope.chars().all(|c| c.is_ascii_alphanumeric() || c == '-');
    if !is_sid(user_sid) || !plain {
        return None;
    }
    Some(if scope.is_empty() {
        format!(r"\\.\pipe\device-center-{user_sid}")
    } else {
        format!(r"\\.\pipe\device-center-{user_sid}-{scope}")
    })
}

/// Whether `text` has the shape of a SID string (`S-1-5-21-…`): it goes into SDDL and a name.
fn is_sid(text: &str) -> bool {
    let mut parts = text.split('-');
    parts.next() == Some("S")
        && parts.clone().count() >= 2
        && parts.all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Who this process runs as: its user and its logon session. Not logged: the SIDs name the
/// user.
#[cfg(windows)]
pub struct Identity {
    user: String,
    access: String,
}

#[cfg(windows)]
impl std::fmt::Debug for Identity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Identity").finish_non_exhaustive()
    }
}

#[cfg(windows)]
impl Identity {
    /// This process's user and logon session.
    ///
    /// # Errors
    /// The system's, when the process token cannot be read.
    pub fn current() -> io::Result<Self> {
        let (user, logon) = crate::sys::security::current_sids()?;
        let access = access_for(&logon).ok_or_else(not_a_sid)?;
        Ok(Self { user, access })
    }

    /// This user's SID string, to compare with [`client_user`] and [`server_user`].
    #[must_use]
    pub fn user(&self) -> &str {
        &self.user
    }

    /// The pipe's name for this user; see [`name_for`].
    ///
    /// # Errors
    /// `InvalidInput` when `scope` is not plain letters, digits and `-`.
    pub fn pipe_name(&self, scope: &str) -> io::Result<String> {
        name_for(&self.user, scope).ok_or_else(not_a_sid)
    }
}

#[cfg(windows)]
fn not_a_sid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, "not a SID or a plain scope")
}

/// One instance of the pipe, made before there is a runtime, served by [`Instance::serve`].
#[cfg(windows)]
#[derive(Debug)]
pub struct Instance(std::os::windows::io::OwnedHandle);

#[cfg(windows)]
impl Instance {
    /// Makes an instance of the pipe `name` that only `identity`'s logon session may open, with
    /// remote clients refused. With `first`, it fails with `PermissionDenied` when the pipe
    /// already exists: that is how one app per user is kept.
    ///
    /// # Errors
    /// The system's.
    pub fn create(name: &str, identity: &Identity, first: bool) -> io::Result<Self> {
        crate::sys::security::create_instance(name, &identity.access, first).map(Self)
    }

    /// Serves the instance. Call it on a tokio runtime.
    ///
    /// # Errors
    /// The system's, when the runtime cannot take the instance.
    pub fn serve(self) -> io::Result<tokio::net::windows::named_pipe::NamedPipeServer> {
        crate::sys::security::serve(self.0)
    }
}

/// The SID string of the user running the client at the other end of `pipe`.
///
/// # Errors
/// The system's, when the client process or its token cannot be read.
#[cfg(windows)]
pub fn client_user(pipe: &tokio::net::windows::named_pipe::NamedPipeServer) -> io::Result<String> {
    use std::os::windows::io::AsHandle as _;
    crate::sys::security::client_user(pipe.as_handle())
}

/// The SID string of the user running the app at the other end of `pipe`.
///
/// # Errors
/// The system's, when the app's process or its token cannot be read.
#[cfg(windows)]
pub fn server_user(pipe: &tokio::net::windows::named_pipe::NamedPipeClient) -> io::Result<String> {
    use std::os::windows::io::AsHandle as _;
    crate::sys::security::server_user(pipe.as_handle())
}

/// The id of the process serving the other end of `pipe`.
///
/// # Errors
/// The system's.
#[cfg(windows)]
pub fn server_process(pipe: &tokio::net::windows::named_pipe::NamedPipeClient) -> io::Result<u32> {
    use std::os::windows::io::AsHandle as _;
    crate::sys::security::server_process(pipe.as_handle())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_access_list_has_one_entry_for_the_logon_session() {
        assert_eq!(
            access_for("S-1-5-5-0-123456").as_deref(),
            Some("D:P(A;;GRGW;;;S-1-5-5-0-123456)")
        );
        // Anything else could add entries.
        assert_eq!(access_for("S-1-5-5-0-1)(A;;GA;;;WD"), None);
        assert_eq!(access_for("WD"), None);
        assert_eq!(access_for(""), None);
        assert_eq!(access_for("S-1"), None);
        assert_eq!(access_for("S-1-5-"), None);
    }

    #[test]
    fn the_name_is_the_users_own() {
        let user = "S-1-5-21-1-2-3-1001";
        assert_eq!(
            name_for(user, "").as_deref(),
            Some(r"\\.\pipe\device-center-S-1-5-21-1-2-3-1001")
        );
        assert_eq!(
            name_for(user, "t7").as_deref(),
            Some(r"\\.\pipe\device-center-S-1-5-21-1-2-3-1001-t7")
        );
        assert_eq!(name_for(user, r"..\x"), None);
        assert_eq!(name_for("Everyone", ""), None);
    }
}
