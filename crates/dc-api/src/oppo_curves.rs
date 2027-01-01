//! The curves of `OnePlus`, OPPO and realme earbuds as they were before this app first changed them,
//! kept on this computer so they can be put back.
//!
//! One small file in the app's folder: per device and saved curve, the gains it had before the first
//! change. The first is kept and never overwritten. No change is sent while it cannot be written. No
//! name of a curve is kept: it is the person's own words.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use dc_core::DeviceId;

use crate::disk;
use crate::oppo::CustomCurve;

const FILE: &str = "oppo-curves.json";
/// More than every curve of many devices takes.
const LIMIT: usize = 64 * 1024;

#[derive(serde::Serialize, serde::Deserialize)]
struct Saved {
    device: DeviceId,
    curve: CustomCurve,
}

/// The store; without a folder nothing is kept, so nothing is changed.
#[derive(Debug, Clone, Default)]
pub(crate) struct Curves(Arc<Mutex<Option<PathBuf>>>);

impl Curves {
    /// Keeps the curves in this folder from now on.
    pub(crate) fn keep_in(&self, dir: &Path) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(dir.to_owned());
    }

    /// Keeps `curve`, the gains a saved curve of `device` has now, unless one is already kept for
    /// it. An error means nothing is kept: the file cannot be written, or holds what this app cannot
    /// read, which is never written over.
    pub(crate) fn keep(&self, device: DeviceId, curve: CustomCurve) -> std::io::Result<()> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(dir) = dir.as_deref() else {
            return Err(ErrorKind::NotFound.into());
        };
        let mut all = read(dir)?;
        if all
            .iter()
            .any(|s| s.device == device && s.curve.preset() == curve.preset())
        {
            return Ok(());
        }
        all.push(Saved { device, curve });
        disk::replace(dir, FILE, &serde_json::to_string(&all)?)
    }

    /// The curves kept for `device`; none where the file cannot be read.
    pub(crate) fn of(&self, device: DeviceId) -> Vec<CustomCurve> {
        let dir = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(dir) = dir.as_deref() else {
            return Vec::new();
        };
        let all = read(dir).unwrap_or_default();
        let mine = all.into_iter().filter(|s| s.device == device);
        mine.map(|s| s.curve).collect()
    }
}

fn read(dir: &Path) -> std::io::Result<Vec<Saved>> {
    match disk::read(&dir.join(FILE), LIMIT) {
        Ok(Some(bytes)) if bytes.len() <= LIMIT => Ok(serde_json::from_slice(&bytes)?),
        Ok(_) => Err(ErrorKind::InvalidData.into()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(Vec::new()),
        Err(error) => Err(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_curve_is_kept_and_a_broken_file_is_not_written_over() {
        let dir = tempfile::tempdir().unwrap();
        let curves = Curves::default();
        let device = DeviceId::from_bytes([1; 16]);
        let first = CustomCurve::new(4, &[1, 2]).unwrap();
        assert!(curves.keep(device, first).is_err(), "no folder yet");
        curves.keep_in(dir.path());
        curves.keep(device, first).unwrap();
        curves
            .keep(device, CustomCurve::new(4, &[3, 3]).unwrap())
            .unwrap();
        assert_eq!(curves.of(device), [first]);
        assert_eq!(curves.of(DeviceId::from_bytes([2; 16])), []);
        std::fs::write(dir.path().join(FILE), "not it").unwrap();
        assert!(curves.keep(device, first).is_err());
        assert_eq!(
            std::fs::read_to_string(dir.path().join(FILE)).unwrap(),
            "not it"
        );
    }
}
