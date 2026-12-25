//! The Windows and macOS tray icon, through `tray-icon`. Main thread only (see
//! [`super::main_thread`]).

use std::sync::{Arc, Mutex};

use tray_icon::menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{
    Icon, MouseButton, MouseButtonState, TrayIcon as NativeIcon, TrayIconBuilder, TrayIconEvent,
};

use super::main_thread::{
    MenuLine, NativeTray, event_for, icon_place, menu_lines, rgba_of, tooltip,
};
use super::{EventSink, TrayEvent, TrayModel};
use crate::DesktopError;

/// Where the crate's global click handlers send clicks: the sink of the icon shown last. The
/// handlers are process-wide (`tray-icon` sets them once), so the sink is too.
static SINK: Mutex<Option<EventSink>> = Mutex::new(None);

fn send(event: TrayEvent) {
    let sink = SINK.lock().ok().and_then(|s| s.clone());
    if let Some(sink) = sink {
        sink(event);
    }
}

/// The `tray-icon` icon. Make it on the main thread, once its event loop runs.
#[derive(Default)]
pub struct IconTray {
    icon: Option<NativeIcon>,
}

impl IconTray {
    /// No icon yet: the first [`NativeTray::show`] makes it.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }
}

fn refused(error: impl std::fmt::Display) -> DesktopError {
    DesktopError::Refused(error.to_string())
}

fn menu_of(model: &TrayModel) -> Result<Menu, DesktopError> {
    let menu = Menu::new();
    for line in menu_lines(model) {
        match line {
            MenuLine::Item { id, label, enabled } => {
                menu.append(&MenuItem::with_id(id, label, enabled, None))
            }
            MenuLine::Check {
                id,
                label,
                enabled,
                checked,
            } => menu.append(&CheckMenuItem::with_id(id, label, enabled, checked, None)),
            MenuLine::Separator => menu.append(&PredefinedMenuItem::separator()),
        }
        .map_err(refused)?;
    }
    Ok(menu)
}

/// The largest picture, as `tray-icon` takes one.
fn icon_of(model: &TrayModel) -> Option<Icon> {
    let biggest = model.icons.iter().max_by_key(|i| i.width)?;
    let (rgba, width, height) = rgba_of(biggest)?;
    Icon::from_rgba(rgba, width, height).ok()
}

/// A left click, let go, is told with where the icon is; every other event of the icon does nothing.
fn handle_icon_event(event: &TrayIconEvent) {
    if let TrayIconEvent::Click {
        button: MouseButton::Left,
        button_state: MouseButtonState::Up,
        rect,
        ..
    } = event
    {
        let (at, size) = (rect.position, rect.size);
        send(TrayEvent::ActivateAt(icon_place(
            (at.x, at.y),
            (size.width, size.height),
        )));
    }
}

impl NativeTray for IconTray {
    fn show(&mut self, model: &TrayModel, sink: &EventSink) -> Result<(), DesktopError> {
        if let Ok(mut slot) = SINK.lock() {
            *slot = Some(Arc::clone(sink));
        }
        let menu = menu_of(model)?;
        if let Some(icon) = &self.icon {
            icon.set_menu(Some(Box::new(menu)));
            icon.set_tooltip(Some(tooltip(model))).map_err(refused)?;
            icon.set_icon(icon_of(model)).map_err(refused)?;
            return Ok(());
        }
        TrayIconEvent::set_event_handler(Some(|event: TrayIconEvent| handle_icon_event(&event)));
        MenuEvent::set_event_handler(Some(Arc::new(|event: MenuEvent| {
            if let Some(event) = event_for(&event.id.0) {
                send(event);
            }
        })));
        let mut builder = TrayIconBuilder::new()
            .with_id("device-center")
            .with_tooltip(tooltip(model))
            .with_menu(Box::new(menu))
            // A left click is the app's (its batteries); the menu is on the right.
            .with_menu_on_left_click(false);
        if let Some(icon) = icon_of(model) {
            builder = builder.with_icon(icon);
        }
        self.icon = Some(builder.build().map_err(refused)?);
        Ok(())
    }

    fn hide(&mut self) {
        // Dropping the icon takes it off the tray.
        self.icon = None;
        if let Ok(mut slot) = SINK.lock() {
            *slot = None;
        }
    }
}
