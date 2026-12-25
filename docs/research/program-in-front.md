# Which program is in front

For switching scenes by program (`dc_desktop::front`). Read and tried 2026-12-24. Only the program's name is wanted, never a window's title.

| Desktop | Way | Tried |
|---|---|---|
| X11 | `_NET_ACTIVE_WINDOW` of the root window, `WM_CLASS` of that window ([EWMH](https://specifications.freedesktop.org/wm-spec/latest/ar01s03.html)) | Openbox on Xvfb: two xterms of different classes were named |
| Wayland with `zwlr_foreign_toplevel_manager_v1` | the toplevel in the state `activated`, its `app_id` (wlr-foreign-toplevel-management-unstable-v1.xml) | Sway, headless: foot, another `app_id`, and foot again |
| Plasma on Wayland | a script that KWin runs: `workspace.windowActivated`, `resourceClass`, `callDBus` ([API](https://develop.kde.org/docs/plasma/kwin/api/)) | `kwin_wayland --virtual` 5.27.11: the same three; the script was gone afterwards. Plasma 6 names two of them differently; those names are from its documentation and were not tried |
| GNOME on Wayland | none. Mutter has no such protocol, there is no portal, and `org.gnome.Shell.Introspect` answers only to its own programs. An extension could, and we make none | not tried |
| Other desktops on Wayland (COSMIC) | none that is known here | not tried |
| Windows | `SetWinEventHook(EVENT_SYSTEM_FOREGROUND)` out of context, on a thread with a message loop ([docs](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setwineventhook)); `QueryFullProcessImageNameW`, which needs only `PROCESS_QUERY_LIMITED_INFORMATION` | compiled only |
| macOS | `NSWorkspace.frontmostApplication` and `didActivateApplicationNotification`, the bundle's file name. No permission is known to be needed: that one is for windows' titles and input | compiled only |

`cargo run -p dc-desktop --example front -- 10` prints what a desktop says for ten seconds.

**What to know**

- A Flatpak would need the permission to talk to `org.kde.KWin`. The app does not have it, and says so on Plasma.
- An app from the Microsoft Store that Windows draws in its own frame is `ApplicationFrameHost.exe`, like every other such app.
- A Windows program that runs as administrator is still named: the right asked for is the smallest one.
- The names differ between systems ("blender", "blender.exe", "Blender"), so a scene that travels to another system needs its programs added again there.
