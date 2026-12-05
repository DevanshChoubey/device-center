//! The tray icon and its text menu.
//!
//! The app builds a [`TrayModel`] from confirmed device state and hands it to a [`TrayBackend`];
//! clicks come back as [`TrayEvent`]s carrying the [`ActionId`]s the app chose. A left click on the
//! icon is [`TrayEvent::Activate`] (the app opens or raises its window, ruling B 2026-12-05); the
//! right-click menu holds the quick actions.
//!
//! Linux: `StatusNotifierItem` with a D-Bus menu, through `ksni` ([`SniTray`]). Stock GNOME has no
//! tray host: starting then fails with [`DesktopError::NoService`].

use std::sync::Arc;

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
    /// The icon's name and tooltip.
    pub title: String,
    /// The menu, top to bottom.
    pub items: Vec<TrayItem>,
    /// The icon in one or more sizes. The theme icon `device-center` is named too, for desktops
    /// that prefer it when the packages installed it.
    pub icons: Vec<TrayIcon>,
}

/// What happened at the tray.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayEvent {
    /// The icon was clicked.
    Activate,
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

/// One way to show a tray icon. The real one is [`SniTray`]; tests use fakes.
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

#[cfg(target_os = "linux")]
pub use linux::SniTray;

#[cfg(target_os = "linux")]
mod linux {
    use ksni::blocking::{Handle, TrayMethods};
    use ksni::menu::{RadioGroup, RadioItem, StandardItem};
    use ksni::{Category, Icon, MenuItem, OfflineReason, ToolTip};

    use super::{EventSink, TrayBackend, TrayEvent, TrayItem, TrayModel};
    use crate::DesktopError;

    /// The `StatusNotifierItem` tray icon. Blocking: call it from a worker thread.
    #[derive(Default)]
    pub struct SniTray {
        handle: Option<Handle<Sni>>,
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
            "device-center".to_owned()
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
                ..ToolTip::default()
            }
        }

        fn activate(&mut self, _x: i32, _y: i32) {
            (self.sink)(TrayEvent::Activate);
        }

        fn menu(&self) -> Vec<MenuItem<Self>> {
            self.model.items.iter().map(menu_item).collect()
        }

        fn watcher_online(&self) {
            (self.sink)(TrayEvent::HostBack);
        }

        fn watcher_offline(&self, _reason: OfflineReason) -> bool {
            (self.sink)(TrayEvent::HostGone);
            // Keep the service: the icon comes back when the host does.
            true
        }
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
                    label: label.clone(),
                    enabled: *enabled,
                    activate: Box::new(move |t: &mut Sni| (t.sink)(TrayEvent::Action(action))),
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
                    select: Box::new(move |t: &mut Sni, i| (t.sink)(TrayEvent::Choose(action, i))),
                    options: options
                        .iter()
                        .map(|label| RadioItem {
                            label: label.clone(),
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
            ksni::Error::Watcher(_) | ksni::Error::WontShow => DesktopError::NoService,
            ksni::Error::Dbus(e) => DesktopError::NoBus(e.to_string()),
            other => DesktopError::Refused(other.to_string()),
        }
    }

    impl TrayBackend for SniTray {
        fn start(&mut self, model: TrayModel, sink: EventSink) -> Result<(), DesktopError> {
            if let Some(handle) = &self.handle
                && !handle.is_closed()
            {
                self.show(model);
                return Ok(());
            }
            let handle = Sni { model, sink }.spawn().map_err(error_of)?;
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
}
