//! Whether the app runs inside a Flatpak sandbox, where some of the desktop is out of reach.

use std::path::Path;

/// The file Flatpak puts at the root of every sandbox (flatpak 1.14.6, common/flatpak-run.c).
pub const FLATPAK_INFO: &str = "/.flatpak-info";

/// Whether `marker` (the app passes [`FLATPAK_INFO`], a test its own path) says this is a Flatpak
/// sandbox.
#[must_use]
pub fn in_flatpak(marker: &Path) -> bool {
    marker.is_file()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_marker_file_says_it_is_a_sandbox() {
        let tmp = tempfile::tempdir().unwrap();
        let marker = tmp.path().join(".flatpak-info");
        assert!(!in_flatpak(&marker));
        std::fs::write(&marker, "[Application]\n").unwrap();
        assert!(in_flatpak(&marker));
    }
}
