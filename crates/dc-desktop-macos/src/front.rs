//! The program in front: `NSWorkspace`'s frontmost application, reported each time another one comes there. The calls
//! are in `src/sys/front.rs`; not reached by tests (rule E5), the hardware checklist covers them.
//!
//! A program is named by its bundle, as in "Blender" for `Blender.app`: that is the same in every language, and has
//! nothing of the person in it. This asks for no permission; a window's title would need one and is never read.

#[cfg(target_os = "macos")]
pub use crate::sys::front::Watch;

/// Called with the name of the program, on the main thread. Must not block.
pub type OnFront = Box<dyn Fn(&str)>;

/// It was not started on the app's main thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the program in front can only be watched on the main thread")]
pub struct NoFront;

/// The name of a bundle from the last part of its path: "Blender" from "Blender.app".
#[must_use]
pub fn bundle_name(last_part: &str) -> Option<&str> {
    let name = last_part.strip_suffix(".app").unwrap_or(last_part);
    (!name.is_empty()).then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bundle_is_named_without_its_ending() {
        assert_eq!(bundle_name("Blender.app"), Some("Blender"));
        assert_eq!(bundle_name("quake"), Some("quake"));
        assert_eq!(bundle_name(".app"), None);
        assert_eq!(bundle_name(""), None);
    }
}
