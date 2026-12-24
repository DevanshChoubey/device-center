//! Who made a download. A checksum from the same place as the file proves nothing, so
//! `SHA256SUMS` must carry a minisign (ed25519) signature from the key built into the app.
//!
//! The version is checked through the signed file names: a file is taken only under the exact
//! name that the wanted version's file has, so the signed files of an old release cannot be
//! offered again as a newer one.

use std::fmt::Write as _;

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

/// The public key releases are signed with: the second line of `minisign.pub`.
///
/// The owner holds the secret half (`docs/updates.md`). With `None` the app only tells about a new
/// version and opens its page; it downloads and installs nothing.
// On one line: `release.yml` reads it from here.
#[rustfmt::skip]
pub const PUBLIC_KEY: Option<&str> = Some("RWTY/qrp0HoibpAMGEAYVs8lpzMva9ZTlHTGXmaJeEqQuujO2x67b/Vg");

/// Why a download is not used.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VerifyError {
    /// The key built in is not a minisign public key.
    #[error("the built-in public key is not valid")]
    Key,
    /// No valid signature of this `SHA256SUMS` by the key.
    #[error("the signature of SHA256SUMS is not valid")]
    Signature,
    /// The signed `SHA256SUMS` has no line, or more than one, for the file.
    #[error("the signed SHA256SUMS does not list this file")]
    NotListed,
    /// The file is not the one that was signed.
    #[error("the file does not match its checksum")]
    Checksum,
}

/// A `SHA256SUMS` whose signature was checked.
pub(crate) struct SignedSums(String);

impl SignedSums {
    /// Checks `signature` (the text of `SHA256SUMS.minisig`) over `sums` against `public_key`.
    /// Only the pre-hashed form, which current minisign writes, is taken.
    ///
    /// # Errors
    /// [`VerifyError::Key`] or [`VerifyError::Signature`].
    pub(crate) fn open(
        public_key: &str,
        sums: &[u8],
        signature: &[u8],
    ) -> Result<Self, VerifyError> {
        let key = PublicKey::from_base64(public_key).map_err(|_| VerifyError::Key)?;
        let signature = std::str::from_utf8(signature).map_err(|_| VerifyError::Signature)?;
        let signature = Signature::decode(signature).map_err(|_| VerifyError::Signature)?;
        key.verify(sums, &signature, false)
            .map_err(|_| VerifyError::Signature)?;
        String::from_utf8(sums.to_vec())
            .map(Self)
            .map_err(|_| VerifyError::Signature)
    }

    /// Whether `bytes` are the file listed as `name`.
    ///
    /// # Errors
    /// [`VerifyError::NotListed`] or [`VerifyError::Checksum`].
    pub(crate) fn check(&self, name: &str, bytes: &[u8]) -> Result<(), VerifyError> {
        let mut listed = self.0.lines().filter_map(|line| {
            let (hex, file) = line.split_once(' ')?;
            // `sha256sum` writes two spaces, or a space and `*` for binary mode.
            let file = file.strip_prefix([' ', '*'])?;
            (file == name).then_some(hex)
        });
        let (Some(want), None) = (listed.next(), listed.next()) else {
            return Err(VerifyError::NotListed);
        };
        let mut have = String::with_capacity(64);
        for byte in Sha256::digest(bytes) {
            // Writing into a `String` cannot fail.
            let _ = write!(have, "{byte:02x}");
        }
        if have == want {
            Ok(())
        } else {
            Err(VerifyError::Checksum)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_key_is_a_minisign_public_key() {
        let key = PUBLIC_KEY.expect("a key is built in");
        assert!(PublicKey::from_base64(key).is_ok());
    }

    /// `release.yml` reads the key from this file with `sed`, one line at a time, to check that the
    /// secret key signs for it. A line that is wrapped would be missed there.
    #[test]
    fn the_release_workflow_finds_the_key_on_one_line() {
        let line = format!(
            "pub const PUBLIC_KEY: Option<&str> = Some(\"{}\");",
            PUBLIC_KEY.expect("a key is built in")
        );
        assert!(include_str!("verify.rs").lines().any(|have| have == line));
    }
}
