# The tray: what a person gets on each system

Written 2026-12-24. "Before" is 0.1.25. Design: `design/mock/tray-batteries.js`, notes in `design/mock/NOTES.md` ("Batteries in the tray").

| System | Left click | Right click | Hover | Before |
|---|---|---|---|---|
| Windows | Opens the app's window; with the setting below, the batteries popover beside the icon | Native menu, batteries on top | The three lowest levels, a line each (Windows shows 127 characters at most) | The same click; hover said "Device Center" |
| macOS | Opens the app's window; with the setting below, the batteries popover under the menu bar | Native menu, batteries on top | The three lowest levels | As Windows |
| Linux, KDE Plasma | Opens the app's window | Native menu, batteries on top | "Device Center" and the three lowest levels | The same clicks; hover said "Device Center" |
| Linux, GNOME with the AppIndicator extension | One click opens the native menu, batteries on top; a double click opens the app's window | The native menu | Nothing: the extension shows no hover text | The same |
| Linux, GNOME without the extension | There is no icon: GNOME has no tray of its own. Settings says so | | | The same |

Before, the menu had a headphone's level beside its name, further down an "Other devices" section with five at most, the low ones first, and a dash for
every value that was not current.

Not checked on a real desktop: Plasma, Cinnamon, Xfce and others show the icon through the same `StatusNotifierItem`; how each treats the hover text is theirs.

Sources: GNOME, the extension's own code (`ubuntu/gnome-shell-extension-appindicator`, `master`, read 2026-12-24: `IndicatorStatusIcon.vfunc_button_press_event`
opens the menu after the double click time, `_maybeHandleDoubleClick` calls `Activate`, no code reads `ToolTip`). Plasma, bugs.kde.org (left click calls `Activate`,
right click opens the menu). Windows and macOS, tray-icon 0.28 (`TrayIconEvent::Click` with the icon's place).

## Why there is no popover on Linux

Wayland lets no ordinary window say where it goes, and no Linux tray tells a place that could be used, so the window would open in the middle of the screen. When the
app's window is closed there, no window loop runs either (`run_loop.rs`). The native menu says the same things in the same order.

## The popover's window (Windows, macOS)

Behind "Show the batteries when I click the tray icon" in Settings, off by default, as nobody has tried it on those systems yet. While it is off the window is never
made, and a click opens the app's window. Turning it on makes the window with the next frame, turning it off takes it away.

`crates/dc-app/src/tray_window.rs`. A second window of the app, made hidden with the first frame in which the setting is on, then only shown and hidden. Hidden, it asks for no
frame, makes no list and asks no device: everything it shows is what the app has already read. If it cannot be shown, or has drawn nothing after
1.5 s, the click opens the app's window as before.

Measured 2026-12-24 on Linux under X11 (Xvfb, openbox), with the real window loop, one pair of headphones and three other devices: over 30 s with the app's window open, 7
frames with the popover's window in being and 7 without it, and none of the popover's own; with everything hidden, 5 in 20 s and none of the popover's own.

## The icon's mark

A red dot while a connected device is low, when "Mark the tray icon when a battery is low" is on (off by default). On Linux the marked icon is sent as a picture without
the theme's name, as a desktop prefers the name.
