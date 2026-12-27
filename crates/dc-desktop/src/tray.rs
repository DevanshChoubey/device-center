//! The tray icon and its text menu.
//!
//! The app builds a [`TrayModel`] from confirmed device state and hands it to a [`TrayBackend`];
//! clicks come back as [`TrayEvent`]s carrying the [`ActionId`]s the app chose. A left click on the
//! icon is [`TrayEvent::Activate`] (the app opens or raises its window, ruling B 2026-12-05), or
//! [`TrayEvent::ActivateAt`] where the system says where the icon is (the app shows its batteries
//! beside it); the right-click menu holds the quick actions. What a person gets on each system is
//! in `docs/tray.md`.
//!
//! Linux: `StatusNotifierItem` with a D-Bus menu, through `ksni` (`SniTray`), on the desktop
//! thread. Stock GNOME has no tray host: starting then fails with [`DesktopError::NoService`].
//!
//! Windows and macOS: `tray-icon` (`IconTray`), which must live on the app's main thread; the
//! desktop thread reaches it through a [`TrayProxy`] (see [`main_thread_tray`]). The same crate on
//! Linux would need GTK, so Linux keeps `ksni`.

use std::sync::Arc;

#[cfg(any(windows, target_os = "macos"))]
mod icon_tray;
mod main_thread;

#[cfg(any(windows, target_os = "macos"))]
pub use icon_tray::IconTray;
pub use main_thread::{
    MainTray, MenuLine, NativeTray, START_WAIT, TrayProxy, event_for, icon_place, main_thread_tray,
    menu_lines, rgba_of, tooltip,
};

use crate::DesktopError;

/// What a menu entry stands for, as the app numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ActionId(pub u32);

/// One entry of the text menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrayItem {
    /// A line that does something when clicked; drawn greyed out when not `enabled`.
    Action {
        /// Its text.
        label: String,
        /// What a click asks for.
        action: ActionId,
        /// Whether it can be clicked.
        enabled: bool,
    },
    /// One choice out of several (a listening mode). `selected` is the confirmed choice, or none
    /// when it is not known; a click asks for a choice, it does not make it.
    Choice {
        /// The choices' text.
        options: Vec<String>,
        /// The confirmed choice.
        selected: Option<usize>,
        /// Whether a choice can be clicked (not while one is waiting for the device).
        enabled: bool,
        /// What a click asks for, with the index of the option.
        action: ActionId,
    },
    /// A line between groups.
    Separator,
}

/// A picture for the icon: ARGB32, network byte order, `width` × `height`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrayIcon {
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
    /// The pixels.
    pub argb: Vec<u8>,
}

/// Everything the tray shows.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TrayModel {
    /// The icon's name, and its hover text when `hover` is empty.
    pub title: String,
    /// The hover text, a line each. It holds names the devices gave themselves.
    pub hover: Vec<String>,
    /// The menu, top to bottom.
    pub items: Vec<TrayItem>,
    /// The icon in one or more sizes. The theme icon `device-center` is named too, for desktops
    /// that prefer it when the packages installed it, unless the icon is `marked`.
    pub icons: Vec<TrayIcon>,
    /// `icons` carry a mark the theme icon does not have.
    pub marked: bool,
}

/// Where the icon is on the screen, in physical pixels from the main screen's top left corner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IconPlace {
    /// Its left edge.
    pub x: i32,
    /// Its top edge.
    pub y: i32,
    /// Its width.
    pub width: i32,
    /// Its height.
    pub height: i32,
}

/// What happened at the tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// The icon was clicked.
    Activate,
    /// The icon was clicked, and the system says where it is (Windows, macOS).
    ActivateAt(IconPlace),
    /// A menu line was clicked.
    Action(ActionId),
    /// A choice was clicked: the group's action and the option's index.
    Choose(ActionId, usize),
    /// The desktop's tray went away (its host stopped). The icon may come back with it.
    HostGone,
    /// The desktop's tray is back.
    HostBack,
}

/// Where a backend sends its events. Called on the backend's own thread: it must not block.
pub type EventSink = Arc<dyn Fn(TrayEvent) + Send + Sync>;

/// One way to show a tray icon. The real ones are `SniTray` (Linux) and [`TrayProxy`] (Windows,
/// macOS); tests use fakes.
pub trait TrayBackend: Send {
    /// Shows the icon with `model`.
    ///
    /// # Errors
    /// [`DesktopError::NoService`] when the desktop has no tray, another [`DesktopError`] when the
    /// icon cannot be shown.
    fn start(&mut self, model: TrayModel, sink: EventSink) -> Result<(), DesktopError>;

    /// Replaces what a started icon shows.
    fn show(&mut self, model: TrayModel);

    /// Takes the icon away. It can be started again.
    fn stop(&mut self);
}

/// This system's tray: on Linux `SniTray`, on its own; on Windows and macOS a [`TrayProxy`], and
/// the [`MainTray`] the app keeps on its main thread and pumps (`wake` gets it to do so).
/// `sandboxed`: the app runs in a Flatpak sandbox ([`crate::sandbox::in_flatpak`]; Linux only).
#[must_use]
pub fn for_this_system(
    wake: crate::service::Wake,
    sandboxed: bool,
) -> (Box<dyn TrayBackend>, Option<MainTray>) {
    #[cfg(any(windows, target_os = "macos"))]
    {
        let _ = sandboxed;
        let (proxy, host) =
            main_thread_tray(Box::new(|| Box::new(IconTray::new())), wake, START_WAIT);
        (Box::new(proxy), Some(host))
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        drop(wake);
        (Box::new(SniTray::new(sandboxed)), None)
    }
}

#[cfg(target_os = "linux")]
pub use linux::SniTray;

#[cfg(target_os = "linux")]
mod linux {
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::{RadioGroup, RadioItem, StandardItem};
    use ksni::{Category, Icon, MenuItem, ToolTip};

    use super::{EventSink, TrayBackend, TrayEvent, TrayItem, TrayModel};
    use crate::DesktopError;

    /// The `StatusNotifierItem` tray icon. Blocking: call it from a worker thread.
    #[derive(Default)]
    pub struct SniTray {
        handle: Option<Handle<Sni>>,
        /// Register by the connection's unique name. ksni otherwise owns a new
        /// `org.kde.StatusNotifierItem-<pid>-<count>` at each start, which a sandbox refuses.
        nameless: bool,
    }

    impl SniTray {
        /// A tray not shown yet. `sandboxed`: it must not own a bus name.
        #[must_use]
        pub fn new(sandboxed: bool) -> Self {
            Self {
                handle: None,
                nameless: sandboxed,
            }
        }
    }

    struct Sni {
        model: TrayModel,
        sink: EventSink,
    }

    impl ksni::Tray for Sni {
        fn id(&self) -> String {
            "device-center".to_owned()
        }

        fn category(&self) -> Category {
            Category::Hardware
        }

        fn title(&self) -> String {
            self.model.title.clone()
        }

        fn icon_name(&self) -> String {
            // A desktop prefers the name to the pictures, and the theme's icon has no mark.
            if self.model.marked {
                String::new()
            } else {
                "device-center".to_owned()
            }
        }

        fn icon_pixmap(&self) -> Vec<Icon> {
            self.model
                .icons
                .iter()
                .map(|i| Icon {
                    width: i.width,
                    height: i.height,
                    data: i.argb.clone(),
                })
                .collect()
        }

        fn tool_tip(&self) -> ToolTip {
            ToolTip {
                title: self.model.title.clone(),
                description: markup(&self.model.hover),
                ..ToolTip::default()
            }
        }

        fn activate(&mut self, _x: i32, _y: i32, _token: Option<String>) {
            (self.sink)(TrayEvent::Activate);
        }

        fn menu(&self) -> Vec<MenuItem<Self>> {
            self.model.items.iter().map(menu_item).collect()
        }

        fn tray_available(&self) {
            (self.sink)(TrayEvent::HostBack);
        }

        fn tray_unavailable(&self, _reason: ksni::Error) -> bool {
            (self.sink)(TrayEvent::HostGone);
            // Keep the service: the icon comes back when the host does.
            true
        }
    }

    /// `label` so that the desktop shows it as it is: a single "_" would mark an access key and not
    /// be shown.
    fn shown(label: &str) -> String {
        label.replace('_', "__")
    }

    /// The tooltip's description, which desktops read as markup: a device's name stays text. One
    /// line, as not every desktop keeps a line break.
    fn markup(lines: &[String]) -> String {
        let text = lines.join(" \u{b7} ");
        text.replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;")
    }

    fn menu_item(item: &TrayItem) -> MenuItem<Sni> {
        match item {
            TrayItem::Action {
                label,
                action,
                enabled,
            } => {
                let action = *action;
                StandardItem {
                    label: shown(label),
                    enabled: *enabled,
                    activate: Box::new(move |t: &mut Sni, _| (t.sink)(TrayEvent::Action(action))),
                    ..StandardItem::default()
                }
                .into()
            }
            TrayItem::Choice {
                options,
                selected,
                enabled,
                action,
            } => {
                let action = *action;
                RadioGroup {
                    // Out of range selects nothing: a mode that is not known is not ticked.
                    selected: selected.unwrap_or(usize::MAX),
                    select: Box::new(move |t: &mut Sni, i, _| {
                        (t.sink)(TrayEvent::Choose(action, i));
                    }),
                    options: options
                        .iter()
                        .map(|label| RadioItem {
                            label: shown(label),
                            enabled: *enabled,
                            ..RadioItem::default()
                        })
                        .collect(),
                }
                .into()
            }
            TrayItem::Separator => MenuItem::Separator,
        }
    }

    fn error_of(error: ksni::Error) -> DesktopError {
        match error {
            ksni::Error::NoWatcher | ksni::Error::NoHost => DesktopError::NoService,
            ksni::Error::Dbus(e) => DesktopError::NoBus(e.to_string()),
            // It is open to more kinds.
            other => DesktopError::Refused(other.to_string()),
        }
    }

    impl TrayBackend for SniTray {
        fn start(&mut self, model: TrayModel, sink: EventSink) -> Result<(), DesktopError> {
            if let Some(handle) = &self.handle
                && !handle.is_stopped()
            {
                self.show(model);
                return Ok(());
            }
            let handle = Sni { model, sink }
                .disable_dbus_name(self.nameless)
                .spawn()
                .map_err(error_of)?;
            self.handle = Some(handle);
            Ok(())
        }

        fn show(&mut self, model: TrayModel) {
            if let Some(handle) = &self.handle {
                handle.update(|t| t.model = model);
            }
        }

        fn stop(&mut self) {
            if let Some(handle) = self.handle.take() {
                handle.shutdown().wait();
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_a_sandboxed_tray_owns_no_bus_name() {
            assert!(SniTray::new(true).nameless);
            assert!(!SniTray::new(false).nameless);
            assert!(!SniTray::default().nameless);
        }

        // derived-doc: the "ToolTip" property of org.kde.StatusNotifierItem, whose description may
        // hold "a subset of the HTML markup language", as ksni 0.3.8 quotes it (src/tray.rs:114-115).
        #[test]
        fn a_device_name_is_no_markup_in_the_hover_text() {
            let lines = ["<b>Pad</b> & Co: 9%".to_owned(), "Mouse: 62%".to_owned()];
            assert_eq!(
                markup(&lines),
                "&lt;b&gt;Pad&lt;/b&gt; &amp; Co: 9% \u{b7} Mouse: 62%"
            );
        }

        #[test]
        fn a_marked_icon_is_not_replaced_by_the_themes() {
            use ksni::Tray as _;
            let name = |marked| {
                let model = TrayModel {
                    marked,
                    ..TrayModel::default()
                };
                let sink: EventSink = std::sync::Arc::new(|_| {});
                Sni { model, sink }.icon_name()
            };
            assert_eq!(name(false), "device-center");
            assert_eq!(name(true), "");
        }

        // derived-doc: the "label" property of com.canonical.dbusmenu, as ksni 0.3.8 quotes it
        // (src/menu/mod.rs:104-110): "__" is shown as "_", and a single "_" is not shown.
        #[test]
        fn a_name_keeps_its_underscore() {
            let action = crate::tray::ActionId(1);
            let item = TrayItem::Action {
                label: "Pad_2: 62%".to_owned(),
                action,
                enabled: true,
            };
            assert!(matches!(
                menu_item(&item),
                MenuItem::Standard(item) if item.label == "Pad__2: 62%"
            ));
        }
    }
}
