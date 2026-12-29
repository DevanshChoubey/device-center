# Actions

An action opens something, types a text, presses keys or puts a scene on. A person gives it to a mouse button or a key. The pages are under Settings, Actions; the
kind "Actions" stands on the page of what each button does. Mock: `design/mock/actions.js`, `design/mock/NOTES.md`.

## How a press becomes an action

1. The action gets a key that usual keyboards do not have: F13 to F24, some with Shift or Ctrl (`dc-desktop/src/shortcuts/action_key.rs`). The key belongs to the action,
   so two buttons can send the same one.
2. The key is one that no button is known to send: devices that were not read are read first, and what a device that is away did last and the copies in
   `key-backups` count too. The system is asked for it (`GlobalShortcuts` portal, `RegisterHotKey`, Carbon). When it is this app's, it is written to `actions.json`, and
   only then to the device, with the change that every key gets and that the device confirms (`dc-app/src/core/actions.rs`). Each step waits for its turn, and
   right before the device is written to it is looked at again: the action is there, has this key, and nothing else was chosen for the button since.
3. When the key comes, the app does the action. It hears no other key. When the app does not run, the button does nothing.

Which button has which action is what the devices say they do. What each said last is in `action-places.json`, with its time, for when the device is away; the pages say "as
last read" then. "Put the original back" is the usual one. The key of a deleted action is remembered, so
that the page of a button that still sends it can say so.

## What each system does

| | Keys for apps | Typing |
|---|---|---|
| Linux, Wayland | `GlobalShortcuts` portal; the person agrees once in the desktop's window | `RemoteDesktop` portal and EI; the person agrees once |
| Linux, X11 | the same portal where there is one | `XTest` |
| Windows | `RegisterHotKey` | `SendInput`; not into a program that runs as administrator |
| macOS | Carbon hot keys | `CGEvent`; needs Accessibility |

A text is typed whole or not at all: when the keyboard layout in use lacks one letter, nothing is typed. While the person holds Shift, Ctrl, Alt or the logo key at the
start, it waits, and the time to type begins after that; one that is pressed in the middle changes what is typed. Text goes to the window in front: if another one takes the focus in the middle, the rest goes there.
Every key is let go when it ends, is stopped or fails. On X11 with Caps Lock on, a letter whose key does not have both cases (é, à, ß) is refused: what comes out is not certain.
When the desktop shows a window at a press, "Stop" and 30 s end the wait. An action that would take more than 30 s is refused before it begins. One that has begun is finished, also by a
computer that is much slower than it should be; only a hang of 10 s at one key, or 5 minutes in all, ends it, and that is told.

**Installed programs** (`dc-desktop/src/programs.rs`): desktop entries on Linux, as their `Exec` says, split without a shell; shortcuts of the Start menu on Windows (apps
of the Store have none and are not listed); the folders Applications on macOS. In a Flatpak there is no list, and no other program can be started.

## Keeping the shortcuts

A desktop takes all shortcuts of the app in one bind and drops those that are left out (`dc-desktop/src/shortcuts/keeper.rs`). So every bind has what the person agreed to and what
the desktop lists for the app. A bind that did not take is not remembered, and what there was is bound again. When a key from `actions.json` is refused at the start, the
other shortcuts are bound without it; the keys of actions rest then until the person asks for them on the page of an action, since the desktop does not say which of them it
does not know. Plasma was not tried: that it lists the shortcuts at once and calls a key "Shift+Launch (7)" is from the review of 2026-12-25.

## Seen on GNOME

observed: GNOME Shell 51.0, xdg-desktop-portal 1.21.1, xdg-desktop-portal-gnome 51.0, gnome-control-center 51.0, xkeyboard-config 2.48 (packages of Ubuntu 26.10), without
a screen and with a second, virtual keyboard, 2026-12-25. No real mouse and no real computer were used.

- A session of `GlobalShortcuts` starts with nothing, also after a restart. It takes one bind; a second one ends with code 2. A bind of what was agreed to before asks
  nobody. A window that is closed leaves the session with nothing. An app that is not installed gets the error "An app id is required".
- A key must be named as the layout names it: F14 to F18 are `XF86Launch5` to `XF86Launch9`; `F15` as a name gives "Disabled". GNOME uses F13 and F20 to F23 itself.
- A held key is reported again and again (36 times in 1.5 s), then `Deactivated` once.
- `ConfigureShortcuts` does nothing for an app whose id has no dot: gnome-control-center answers "Invalid app_id", and the portal does not pass that on. The action
  `launch-panel` of `org.gnome.Settings` with `("applications", ["device-center"])` opens the right page. What is changed there comes as `ShortcutsChanged`. A key that was
  taken away stays away when it is bound again.
- The person can give the shortcut another key on that page. The button still sends the old one then, so the words of the portal ("Press Launch7", "Press <Control>g") are
  compared with the key; words that cannot be read are not taken for a change. A key that is taken away while the app runs is told once, and the page of the action says it.
- With a leave, `dcx action run` opened a session, typed 3 letters and ended in 0.13 to 0.15 s, three times. With a token the desktop does not know, its window came up at the press:
  Ctrl C ended the wait in 0.02 s and closed the window; the limit of 30 s ended it too; after "Share" nothing was typed for that press, and the next one typed.
- The window for typing is called "Remote Desktop" and does not name the app. While something is typed, the sharing sign is shown. Letters the layout lacks are dropped
  without an error, so the app looks them up first.

## The mouse

"Use the mouse" (approved 2026-12-29) goes through the same player as keys (`dc-desktop/src/typing.rs`): it waits until Shift, Ctrl, Alt and the logo key are let go, every button is let go also after "Stop",
a failure, the end of the app or a crash of the thread that plays (`Pressed`), and only one action is done at a time. A button is down for 10 ms; only a program that the system kills in just that moment can leave it so. At most 20 clicks or steps of the wheel, and 2,000 each way for a move (`dc-core/src/pointer.rs`). It is about this computer only: what the
buttons of a device do is never written by it. A file with such an action has version 2, so that an older Device Center says that it is too new.

- **Wayland:** its own leave, with its own token (`pointer-leave`), asked only when an action uses the mouse. It is asked together with the keyboard, because only that says whether Ctrl is held. Not tried on a desktop.
- **X11:** the left button is the one that programs know as such, also when the person has changed left and right. A wheel that cannot turn sideways is told as "not offered".
  observed: Xvfb of Ubuntu, without a window manager, 2026-12-29: a window got the move (120, -30), two clicks 71 ms apart, the right and middle button, two steps of the wheel each way, and the left button with left and right changed.
- **Windows and macOS:** `SendInput` and `CGEvent`. Only compiled; not tried.

## Safety

- No shell: a program and what it is started with are separate values. A batch file of Windows is refused, because a command line would read it.
- One action at a time on this computer (a lock in the data folder), at most 30 s, 100 keys, 2,000 letters, 20 times. "Stop" is on the page and in the tray menu.
- What comes from a file is off, is shown in full, and does nothing before the person turns it on: not from a button, not with "Try it", not with `dcx action run`.
- One from a file is turned on for the first time only on its own page, where all of it is shown (`unread` in `actions.json`). New lines, tabs and special blanks are marked
  where a text is read. What cannot be seen, turns the direction of a text or is for private use is refused (`dc-api/src/actions/seen.rs`).
- A path on another computer (`\\server\…`) is never looked at for a page: Windows would sign in there. Only doing the action opens it.
- When the desktop had to show its window at a press, nothing is typed for that press: another window can be in front by then.
- "Take back" stops an action that types and deletes `typing-leave` and `pointer-leave` at once, and once more when no action is being done any more: one that starts writes it anew. The desktop's own list is not changed.
- No more is saved than is read again (2 MB).
- Texts, programs with their arguments, and keys are in no log, no error and no `Debug` output (`dc_core::sequence`). They are plain text in `actions.json` in the data
  folder, which only this user can read, and the pages say so.
- Keys are recorded only from the events of the app's own window, while "Recording" is shown.
