//! The name Windows shows on the app's notifications. A program without a package tells Windows its id (its
//! "`AppUserModelID`"), name and picture in the user's registry.
//!
//! derived-doc: Microsoft's own library does it this way, at run time and without a Start menu shortcut
//! (`ToastNotificationManagerCompat.cs` of `CommunityToolkit/WindowsCommunityToolkit`, main, read 2026-12-25):
//! `DisplayName` and `IconUri` under `HKEY_CURRENT_USER\Software\Classes\AppUserModelId\<id>`.
//!
//! The setup version and the `.zip` both do it, when they start. The setup program removes the key when it
//! uninstalls (`packaging/windows/device-center.iss`); after a deleted `.zip` folder it stays, with these two values.

use std::path::Path;

use crate::DesktopError;

/// The app's id. Never change it: people's choices about the app's notifications are kept under it.
pub const APP_ID: &str = "DevanshChoubey.DeviceCenter";
/// The key, under `HKEY_CURRENT_USER`. The setup program names it too.
pub const APP_ID_PATH: &str = r"Software\Classes\AppUserModelId\DevanshChoubey.DeviceCenter";
/// The picture the setup program puts beside the app. The `.zip` has none, and Windows shows its own.
pub const ICON_FILE: &str = "device-center.png";

const NAME: (&str, &str) = ("DisplayName", "Device Center");
const ICON: &str = "IconUri";

/// The values under [`APP_ID_PATH`]. The real one is `WinAppIdKey` (Windows); tests use fakes.
pub trait AppIdKey {
    /// The value `name`, or `None` when there is none.
    ///
    /// # Errors
    /// [`DesktopError::Io`] when the key cannot be read.
    fn get(&self, name: &str) -> Result<Option<String>, DesktopError>;

    /// Writes the value `name`, and the key when it is not there.
    ///
    /// # Errors
    /// [`DesktopError::Io`] when the key cannot be written.
    fn put(&self, name: &str, value: &str) -> Result<(), DesktopError>;
}

/// Tells Windows the app's name, and its picture when there is one. Writes only what is not there yet.
///
/// # Errors
/// [`DesktopError`] when the name cannot be written: a toast under an id Windows does not know may never show. A
/// picture that cannot be written is no error.
pub fn register(key: &impl AppIdKey, icon: Option<&Path>) -> Result<(), DesktopError> {
    let tell = |name: &str, value: &str| {
        if key.get(name)?.as_deref() == Some(value) {
            return Ok(());
        }
        key.put(name, value)
    };
    tell(NAME.0, NAME.1)?;
    if let Some(icon) = icon.and_then(Path::to_str)
        && let Err(error) = tell(ICON, icon)
    {
        tracing::debug!(%error, "notifications have no picture");
    }
    Ok(())
}

#[cfg(windows)]
pub use windows::WinAppIdKey;

#[cfg(windows)]
mod windows {
    use winreg::RegKey;
    use winreg::enums::HKEY_CURRENT_USER;

    use super::{APP_ID_PATH, AppIdKey};
    use crate::DesktopError;

    /// The real key of the signed-in user.
    #[derive(Debug, Clone, Copy, Default)]
    pub struct WinAppIdKey;

    impl AppIdKey for WinAppIdKey {
        fn get(&self, name: &str) -> Result<Option<String>, DesktopError> {
            let read = RegKey::predef(HKEY_CURRENT_USER)
                .open_subkey(APP_ID_PATH)
                .and_then(|key| key.get_value::<String, _>(name));
            match read {
                Ok(value) => Ok(Some(value)),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                Err(e) => Err(e.into()),
            }
        }

        fn put(&self, name: &str, value: &str) -> Result<(), DesktopError> {
            let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(APP_ID_PATH)?;
            Ok(key.set_value(name, &value)?)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    use super::*;

    #[derive(Default)]
    struct Fake {
        values: RefCell<BTreeMap<String, String>>,
        writes: RefCell<Vec<String>>,
        refuses: Option<&'static str>,
    }

    impl AppIdKey for Fake {
        fn get(&self, name: &str) -> Result<Option<String>, DesktopError> {
            Ok(self.values.borrow().get(name).cloned())
        }

        fn put(&self, name: &str, value: &str) -> Result<(), DesktopError> {
            if self.refuses == Some(name) {
                return Err(DesktopError::Io("permission denied".to_owned()));
            }
            self.writes.borrow_mut().push(name.to_owned());
            self.values
                .borrow_mut()
                .insert(name.to_owned(), value.to_owned());
            Ok(())
        }
    }

    #[test]
    fn windows_is_told_the_name_and_the_picture_once() {
        let key = Fake::default();
        let icon = Path::new(r"C:\Device Center\device-center.png");
        register(&key, Some(icon)).unwrap();
        register(&key, Some(icon)).unwrap();
        let value = |name: &str| key.get(name).unwrap();
        assert_eq!(value("DisplayName").as_deref(), Some("Device Center"));
        assert_eq!(value("IconUri").as_deref(), icon.to_str());
        // The second start writes nothing.
        assert_eq!(*key.writes.borrow(), ["DisplayName", "IconUri"]);
    }

    #[test]
    fn a_copy_without_a_picture_keeps_that_of_the_setup_version() {
        let key = Fake::default();
        register(&key, None).unwrap();
        assert_eq!(key.get("IconUri"), Ok(None));
        key.put("IconUri", "x.png").unwrap();
        register(&key, None).unwrap();
        assert_eq!(key.get("IconUri"), Ok(Some("x.png".to_owned())));
    }

    #[test]
    fn a_picture_that_cannot_be_written_is_no_error_and_a_name_is() {
        let icon = Some(Path::new("x.png"));
        let no_picture = Fake {
            refuses: Some("IconUri"),
            ..Fake::default()
        };
        assert_eq!(register(&no_picture, icon), Ok(()));
        let no_name = Fake {
            refuses: Some("DisplayName"),
            ..Fake::default()
        };
        assert!(register(&no_name, icon).is_err());
    }

    #[test]
    fn the_setup_program_removes_the_key_and_brings_the_picture() {
        let setup = include_str!("../../../../packaging/windows/device-center.iss");
        assert!(APP_ID_PATH.ends_with(APP_ID));
        let key =
            format!("Root: HKCU; Subkey: \"{APP_ID_PATH}\"; Flags: dontcreatekey uninsdeletekey");
        assert!(setup.contains(&key), "{key}");
        assert!(setup.contains(&format!("DestName: \"{ICON_FILE}\"")));
    }
}
