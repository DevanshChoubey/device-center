//! Stable, keyed device ids (rule D7: the address never leaves `dc-api`; logs use the short id).
//!
//! A device's id is the first 16 bytes of `blake3::keyed_hash(key, address bytes)`. The key is
//! random per machine and kept in the user's data directory, so ids are stable across runs on one
//! machine and say nothing about the address to anyone without the key.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Read as _, Write as _};
use std::path::Path;

use dc_core::DeviceId;
use dc_transport::BtAddr;

use crate::ApiError;

/// Name of the key file inside the directory given to [`load_or_create_id_key`].
pub const ID_KEY_FILE: &str = "device-key";

/// The id of the device with address `addr` under `key`.
pub(crate) fn device_id(key: &[u8; 32], addr: BtAddr) -> DeviceId {
    let hash = blake3::keyed_hash(key, &addr.0);
    let mut bytes = [0u8; 16];
    for (out, b) in bytes.iter_mut().zip(hash.as_bytes()) {
        *out = *b;
    }
    DeviceId::from_bytes(bytes)
}

/// Loads the device-id key from `dir/device-key`, creating it (and `dir`) with 32 random bytes
/// when it does not exist. On Unix a new file is created with mode 0600.
///
/// A key file of any other length is an error, never silently replaced: a new key would change
/// every device id.
///
/// # Errors
/// [`ApiError::IdKey`] when the directory or file cannot be created or read, the file has the
/// wrong length, or the system has no random source.
pub fn load_or_create_id_key(dir: &Path) -> Result<[u8; 32], ApiError> {
    crate::ui_guard::may_block("load_or_create_id_key");
    let path = dir.join(ID_KEY_FILE);
    match read_key(&path) {
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        other => return other.map_err(|e| key_error(&path, &e))?,
    }
    fs::create_dir_all(dir).map_err(|e| key_error(dir, &e))?;
    let mut key = [0u8; 32];
    getrandom::fill(&mut key)
        .map_err(|e| ApiError::IdKey(format!("no random source to create a key: {e}")))?;
    match create_new(&path) {
        Ok(mut file) => {
            file.write_all(&key)
                .and_then(|()| file.sync_all())
                .map_err(|e| key_error(&path, &e))?;
            Ok(key)
        }
        // Another process created it first: use theirs.
        Err(e) if e.kind() == ErrorKind::AlreadyExists => {
            read_key(&path).map_err(|e| key_error(&path, &e))?
        }
        Err(e) => Err(key_error(&path, &e)),
    }
}

fn key_error(path: &Path, error: &std::io::Error) -> ApiError {
    ApiError::IdKey(format!("{}: {error}", path.display()))
}

/// Reads the key file: the outer error is I/O, the inner one a file of the wrong length.
fn read_key(path: &Path) -> std::io::Result<Result<[u8; 32], ApiError>> {
    let mut contents = Vec::new();
    OpenOptions::new()
        .read(true)
        .open(path)?
        .read_to_end(&mut contents)?;
    Ok(<[u8; 32]>::try_from(contents.as_slice()).map_err(|_| {
        ApiError::IdKey(format!(
            "{} holds {} bytes, not 32; it is left as is because a new key would change every \
             device id (move it away to start over)",
            path.display(),
            contents.len()
        ))
    }))
}

#[cfg(unix)]
fn create_new(path: &Path) -> std::io::Result<fs::File> {
    use std::os::unix::fs::OpenOptionsExt as _;
    OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
}

#[cfg(not(unix))]
fn create_new(path: &Path) -> std::io::Result<fs::File> {
    OpenOptions::new().write(true).create_new(true).open(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADDR: BtAddr = BtAddr([2, 0, 0, 0, 0, 1]);

    // The microphone backend must name a headset by the id the device manager gives it, or the
    // page would never find its microphone.
    #[cfg(feature = "desktop")]
    #[test]
    fn the_microphone_ids_are_the_manager_ids() {
        let key = [7u8; 32];
        assert_eq!(
            crate::desktop::mic_ids(key).of(ADDR.0),
            device_id(&key, ADDR)
        );
        assert_ne!(
            crate::desktop::mic_ids([8u8; 32]).of(ADDR.0),
            device_id(&key, ADDR)
        );
    }

    #[test]
    fn device_id_matches_blake3_keyed_vector() {
        // derived-doc: BLAKE3 official test vectors,
        // https://github.com/BLAKE3-team/BLAKE3/blob/1.8.2/test_vectors/test_vectors.json
        // (read 2026-11-29): key "whats the Elvish word for friend", input_len 6 (bytes 0..=5),
        // keyed_hash starts 82d3199d0013035682cc7f2a399d4c21.
        let key = *b"whats the Elvish word for friend";
        let id = device_id(&key, BtAddr([0, 1, 2, 3, 4, 5]));
        assert_eq!(id.to_string(), "82d3199d0013035682cc7f2a399d4c21");
    }

    #[test]
    fn device_id_is_keyed_and_stable() {
        let (a, b) = ([7u8; 32], [8u8; 32]);
        assert_eq!(device_id(&a, ADDR), device_id(&a, ADDR));
        assert_ne!(device_id(&a, ADDR), device_id(&b, ADDR));
        assert_ne!(
            device_id(&a, ADDR),
            device_id(&a, BtAddr([2, 0, 0, 0, 0, 2]))
        );
    }

    #[test]
    fn key_is_created_once_and_reloaded() {
        let dir = tempfile::tempdir().unwrap();
        let sub = dir.path().join("data");
        let first = load_or_create_id_key(&sub).unwrap();
        let second = load_or_create_id_key(&sub).unwrap();
        assert_eq!(first, second);
        assert_eq!(fs::read(sub.join(ID_KEY_FILE)).unwrap(), first.to_vec());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            let mode = fs::metadata(sub.join(ID_KEY_FILE))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
    }

    #[test]
    fn key_of_wrong_length_is_an_error_and_left_alone() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(ID_KEY_FILE);
        fs::write(&path, [1u8; 31]).unwrap();
        let err = load_or_create_id_key(dir.path()).unwrap_err();
        assert!(
            matches!(&err, ApiError::IdKey(m) if m.contains("31 bytes")),
            "{err}"
        );
        assert_eq!(fs::read(&path).unwrap(), vec![1u8; 31]);
    }
}
