# Windows and macOS hardware checklist (owner)

The checks for the Windows (WinRT) and macOS (IOBluetooth) transports, on the owner's
WH-1000XM4. Use the test build from the pull request: the **Checks** tab › the `release`
workflow run › **Artifacts** (the `.zip` or setup `.exe` on Windows, the `.dmg` on macOS). A
release's files work too once one carries the transports. Pair the WH-1000XM4 in the OS settings first and connect it. In every command below,
`<id>` is the short id `dcx list` prints. Never run these on a device you cannot pair again.

**When a step fails, capture all of these and attach them to the report:**
1. The OS version: Windows `winver`; macOS  › About This Mac.
2. `dcx --log debug list 2> list-log.txt` and `dcx --log debug status <id> 2> status-log.txt`.
3. `dcx record <id> --out xm4-<os>.txt` for about 20 s while you press the headphones' NC/ambient
   button. The fixture has the address and name replaced.
4. For a frame-level problem only: `dcx --trace-frames status <id> 2> frames.txt`. Frames can hold
   personal data (firmware, settings). Read it before sharing.
5. A screenshot of the app in the failing state.

**Redaction check before sharing.** Find the headphones' real address:
- Windows: Settings › Bluetooth & devices › Devices › the XM4 › More Bluetooth settings ›
  Hardware › Properties › Details › "Bluetooth device address".
- macOS: hold ⌥ and click the Bluetooth menu-bar icon.

Then search every captured file for its last four hex digits, with and without the separator:
- Windows: `findstr /i "0a:ff 0aff 0a-ff" *.txt`
- macOS: `grep -iE "0a:ff|0aff|0a-ff" *.txt`

Expect no match. A match is a D7 bug: report it and do not share the file.

### Windows (x86_64, Windows 10 22H2 or 11)

- **W-0 Install.** Unzip `device-center-<v>-x86_64-pc-windows-msvc.zip` (the release's
  `-setup.exe` installs the same two programs). Open PowerShell in the folder. If SmartScreen
  blocks `device-center.exe`: **More info › Run anyway**. The build is unsigned.
- **W-1 List.** `.\dcx.exe list`. Expect one line with a short id, the name, `WH-1000XM4` and
  `connected`.
  - "model not recognised" is a failure: capture `--log debug list`. The `listed` line shows the
    modalias and UUIDs Windows gave.
  - Also try it with the XM4 switched off (paired, not connected) and Windows' Bluetooth cache
    cold, as on the first start after pairing (`pending`: whether Windows answers
    `DeviceNotConnected` or an empty success here; either way the device must read "not identified
    yet"). Expect the device listed as "not identified yet", never "model not recognised" and
    never a failed listing. With debug logging on, an "uncached service query timed out" line
    means the 5 s re-query limit was hit; record it (`pending`: the limit is our choice).
- **W-2 Address order** (Calls made item 10). Run `.\dcx.exe list` twice and expect the same short
  id. Then connect the XM4 to Linux with the same id key copied from
  `%APPDATA%\device-center\` to `~/.local/share/device-center/`. The same short id there
  confirms the byte order. This is optional; if skipped, the address test stays `pending`.
- **W-3 Battery.** `.\dcx.exe status <id>`. Expect a battery percentage marked live or snapshot
  with a time, plus firmware. Compare it with the headphones' own voice prompt (short press of
  the power button). Never "0%" when unknown.
- **W-4 Mode switch.** Run `.\dcx.exe set <id> mode ambient --level 10`, then `.\dcx.exe set <id>
  mode nc`. Each prints confirmed, and you hear the change. `.\dcx.exe status <id>` shows the new
  mode.
- **W-4b Events** (W4b, `pending`: Microsoft's pages do not say when each fires). With
  `.\dcx.exe watch <id>` running, switch the headphones off, then on. Expect a disconnected and a
  connected update within a few seconds each, with no manual refresh. Then pair and unpair another
  device in Windows Settings: expect the list to refresh once each time (more than one refresh per
  action means `DeviceWatcher.Updated` is noisy; record the count).
  - Idle device (`pending`: a relist right after the callback must see the new status): with no
    `watch` running and the app open, switch the XM4 on. Expect "connected" within a few seconds,
    without any link having been opened.
  - Startup gap: quit the app, switch the XM4 on, start the app. Expect it connected, and no
    device left shown "not connected" after a few seconds. Debug logging shows
  "connection watcher started"; a "connection watcher stopped" warning is a failure.
- **W-5 Live change.** `.\dcx.exe watch <id>`; press the NC/ambient button on the headphones. Each
  press prints a new mode within about 2 s. Ctrl-C ends it.
- **W-6 Disconnect, nothing stale shown as current.** Keep `watch` running and switch the
  headphones off.
  - Expect a "link lost" line, and later values that are stale.
  - `.\dcx.exe status <id>` must not show the battery as live: it shows it as earlier (stale) or
    not connected.
  - With debug logging on, the "rfcomm link closed" line gives the reason (eof, read or write
    HRESULT) and the close result. Record it; it settles whether a zero-length read is end of
    stream and whether `Close` ends a pending read.
  - If another app (the Sony app, say) holds the channel, record the HRESULT `open` shows: a
    busy channel maps to a generic "Windows error 0x..." until a code is observed (W4a review M9,
    rule A6: no guessed code).
  - Also record the negotiated `RfcommDeviceService.ProtectionLevel` against `MaxProtectionLevel`
    (`pending`: the protection level `ConnectAsync` uses is not documented).
- **W-7 Reconnect.** Switch the headphones on. `watch`, or a new `status`, shows them connected
  again with live values within about 30 s and no manual step.
- **W-8 App.** Run `device-center.exe`.
  - Home shows the XM4 card. The headphones page shows the battery.
  - Change the listening mode: it shows pending, then confirmed.
  - Switch the headphones off: the page marks values as earlier or stale and shows the link
    lost. Switch them on: it recovers.
  - No console window opens.
  - From PowerShell or cmd, `.\device-center.exe --version` and `--help` print to that console
    (`pending`: the parent-console attach); redirected to a file, they write the file. cmd and
    PowerShell return to the prompt before the text appears (the GUI program does not hold them),
    so the text may print after the prompt: that is expected, not a failure.
- **W-9 Bluetooth off** (`pending`: that `Radio.StateChanged` reaches the watcher, and that
  `DeviceWatcher.Stopped` fires if the watcher aborts). Turn
  Bluetooth off in Settings, then `.\dcx.exe list`. Expect exactly
  `Cannot list paired Bluetooth devices: Bluetooth error: the Bluetooth adapter is switched off`
  and exit code 1. With the app open, the same change shows the devices as not connected, and
  turning Bluetooth on again recovers without restarting the app. Check with `$LASTEXITCODE`. Turn
  Bluetooth back on. With debug logging on, after off and on the log must still show events and no
  "connection watcher stopped" or "aborted" warning; if it does, the stream has ended and that is
  a failure to record. Also start the app with Bluetooth already off, then turn it on: the
  paired devices must appear without a restart (`pending`: whether `FromIdAsync` works with the
  radio off; the radio change retries it).
- **W-9b Idle device that did not open at start** (`pending`: that Windows raises the paired-state
  watcher's `Updated` for a device whose `FromIdAsync` failed or timed out, and that the retry
  then opens it). With debug logging on, start the app with the XM4 switched off and Bluetooth
  just turned on, so the log may show "paired device not opened" or "open timed out". Leave the
  app idle, then switch the XM4 on: the app must show it connected without a restart or a
  Bluetooth toggle, and switching it off must show it disconnected. Retries are spaced 2 s,
  4 s, ... up to 60 s apart. An `Updated` that arrives inside that spacing is not dropped: the
  watcher keeps one retry for the end of the spacing, so allow 70 s after switching the XM4 on
  before calling it a failure, and note how long after the first "not opened" line you did it.
  Record whether an `Updated` ever arrived; if the device stays missing until Bluetooth is
  toggled, that is a failure to record. (Also `pending`: that a resync whose listing timed out
  is retried on the same spacing, and that a device whose connection handler failed to register
  is retried: both show only as the same "not opened" log lines and a late recovery.)
- **W-9c Radio change with nothing followed, and no adapter at start** (`pending`: the whole
  row; `Radio.StateChanged` and `BluetoothAdapter.GetDefaultAsync` with no adapter). Needs no
  headphones: leave the XM4 paired and switched off, so its card shows as not connected. (1) Start
  `dcx --log debug watch <id>` in a terminal and leave it open (`dcx list` lists once and exits, so it
  cannot show this). With Bluetooth off in Settings, start the app: the XM4 card is not
  connected (Windows has no scan, so Add device shows its "not on this platform" banner and never
  "Bluetooth is off"; the main window draws no listing error). Turn Bluetooth on: within a few
  seconds the XM4 card is still listed, still not connected, and the running `dcx watch <id>` prints
  the relist line, with no connect event and no restart. Turn it off and on again: same each
  time. (2) Disable the Bluetooth adapter in Device Manager, then start the app (the way a
  login start can run before the adapter exists). It must start and stay open, not exit with
  "no Bluetooth adapter". Enable the adapter: within about a minute (the lookup is retried 2 s,
  4 s, ... up to 60 s) the state clears and the devices appear. Record the delay and whether the
  log shows "no adapter to follow" lines meanwhile.
- **W-11 Connect and Disconnect (audio devices only).** Windows connects and disconnects only
  Bluetooth audio devices for apps, through its audio driver's one-shot reconnect and disconnect.
  (1) With the XM4 connected, `.\dcx.exe disconnect <id>` must say it is disconnected only after
  Windows reports it (the Bluetooth settings show it "Paired", not "Connected"), within 30 s. If it
  answers "The system did not report … disconnected in time", record whether the XM4 disconnected
  anyway. (2) `.\dcx.exe connect <id>` brings it back, again only once Windows reports it, and
  music plays through it. (3) The same from the app: Disconnect on the XM4 page, then Connect on
  its card; the page never shows it connected or disconnected before the Bluetooth settings do.
  The XM4 must never get "Windows lets apps connect only Bluetooth audio devices".
  (4) Optional, with a paired device that is not an audio device (a phone, a mouse):
  `.\dcx.exe connect <id>` must say "Windows lets apps connect only Bluetooth audio devices"
  and change nothing.
- **W-12 Galaxy Buds Pro** (optional, if paired here). `.\dcx.exe status <id>` shows the model,
  the battery of each earbud and the case, and noise control, as on Linux; `.\dcx.exe set <id>
  noise-control anc` prints confirmed only when the earbuds report the change.
- **W-13 L2CAP and GATT devices** (optional, only with AirPods, Beats or Edifier earbuds paired
  here). The card and `dcx status` show "L2CAP not available on Windows" (AirPods, Beats) or
  "Bluetooth LE (GATT) devices are not supported on Windows yet" (Edifier) on every reading,
  with nothing after it (no "switch the headphones off and on": a retry cannot change it), never
  a battery and never "not connected" while Windows lists the device connected.
- **W-10 Forget** (optional, sensitive; you will have to pair again).
  - In the app, open the headphones page › Forget. The dialog names the device and model;
    confirm.
  - The XM4 disappears from Windows Settings › Bluetooth.
  - Pair again afterwards.
- **W-14 `dcx` and the running app** (the named pipe, #170).
  - With the app open, `.\dcx.exe status <id>` answers at once with what the app shows, and the
    app keeps the XM4 (no "busy" in either). `.\dcx.exe set <id> noise-control off` changes the
    app's page too.
  - Quit the app (tray › Quit). Within a few seconds `.\dcx.exe status <id>` reaches the XM4
    itself, as with no app; it never says the app "does not answer".
  - Start the app a second time while it runs: the first window comes to the front and no
    second window or tray icon appears.
  - Run the app as administrator (right-click › Run as administrator), then a normal
    `.\dcx.exe status <id>`: record what it says. It must either answer through the app or say
    the app does not answer; it must never reach the XM4 around the running app.
- **W-15 Sound codec** (feature 5). With the XM4 connected, More › Connection: the Codec row
  says "This system chooses the codec and does not let apps read or change it." with a dash,
  and the More row says "Not available on this computer". No chips.
- **W-16 Shortcuts** (`pending`: the whole row; that `RegisterHotKey` with no window delivers
  `WM_HOTKEY` to the hot-key thread, that a combination another app holds fails with
  `ERROR_HOTKEY_ALREADY_REGISTERED`, and that the default output's container id matches the
  XM4's paired device). With the XM4 connected and playing:
  (1) Settings › Shortcuts › "Set…" beside "Next listening mode", press Ctrl Alt N: the row
  shows the keys and "Change…". With another app focused, press Ctrl Alt N: the XM4 changes
  mode and a notification says "{name}: {mode}" / "Confirmed by the headphones."
  (2) Set "Mute or unmute the microphone" to Ctrl Alt M; press it: "microphone muted" /
  "Confirmed by the sound system.", and the Sound settings show the headset microphone muted;
  press again to unmute.
  (3) Set "Connect or disconnect headphones" to Ctrl Alt H; press it: the XM4 disconnects and
  "{name} disconnected" / "Confirmed by the system."; press again: it connects.
  (4) Set the default output to the laptop speakers, press Ctrl Alt N: "Not sure which
  headphones", nothing changes.
  (5) Choose keys another app holds (for example ones a running app registered): the row says
  they are already used by another app and keeps what it had.
  (6) Quit and start the app: the keys still work without setting them again.
  (7) "Change…" beside "Mute or unmute the microphone", then press Ctrl Alt N (the keys of Next
  listening mode): the XM4's mode must not change, and the row says Ctrl Alt N is already set
  for another shortcut. Then "Change…" beside Next listening mode and press Ctrl Alt N again:
  nothing changes and the row keeps Ctrl Alt N.
- **W-17 Connected devices and Address** (feature 6, G123). Connect the XM4 to this computer
  and to a phone, then open More › Connection. (1) "Connected devices" lists the hosts by the
  names the XM4 reports (the names its own app shows), each tagged Playing, Connected or Not
  connected as the headphones say; play music on the phone: Playing moves to it once the
  headphones report the change (record how long that takes, and whether it ever does). No host is called "This computer". (2)
  Disconnect the XM4 (the Disconnect row on its page), open Connection again: the group is one
  row, "Not connected, so the list is not known.", with a dash. (3) Address: "Hidden", "Shown
  only on request". Click Show: the address appears at once, with Hide and the line "Hidden
  again when you leave this page. Device Center never writes it to its log."; it must equal the
  one in the redaction check above. Click Hide; Show again; go back to the device page and open
  Connection: it is hidden again. Steps (3) work connected or not. (4) Run the redaction
  search over `dcx --log debug status <id>` taken while the address is shown: no match.
- **W-18 `dcx shortcut`** (`pending`: the whole row; that `dcx`, a console process, reads Core
  Audio's default output and mutes the headset microphone as the app does). With the XM4 connected
  and playing and the app running, in PowerShell (`echo $LASTEXITCODE` after each):
  (1) `.\dcx.exe shortcut next-mode`: the XM4 changes mode; it prints "{name}: {mode}. Confirmed
  by the headphones." and exits 0. (2) `.\dcx.exe shortcut mute`: "{name}: microphone muted.
  Confirmed by the sound system.", exit 0, and the Sound settings show the headset microphone
  muted; run it again to unmute. (3) `.\dcx.exe shortcut connect`: the XM4 disconnects, "{name}
  disconnected. Confirmed by the system."; run it again: the app's choice, the XM4, connects.
  (4) Set the default output to the laptop speakers; `.\dcx.exe shortcut next-mode`: "Not sure
  which headphones: …Nothing changed.", exit 1, and the XM4 keeps its mode. (5) Quit the app,
  keep the speakers as the output; `.\dcx.exe shortcut connect`: "No headphones to connect. …
  Nothing changed.", exit 1. (6) Start the app; bind `dcx shortcut mute` to a key with Windows'
  own means (a desktop shortcut's "Shortcut key" field) and press it: the microphone mutes.
  Record how you bound it.
- **W-19 Sony v2 Touch Controls** (feature 7, G124; `pending`, **needs v2 hardware**: a Sony
  protocol v2 model with touch controls, such as LinkBuds S, WF-1000XM4, WF-1000XM5 or
  WH-1000XM5; the XM4 is protocol v1 and has none. That the device's T1 function list names
  0xF3 and 0x69 as mos9527 says, and that it answers `F6 03` and `66 30` as BudsLink reads
  them). Connect it and open its page. (1) "More" has Touch Controls, Connection and About;
  Touch Controls' line is "Left … · right …" on earbuds, or the cycle on headphones. Record the
  model, the firmware and `dcx status <id>`. (2) Open Touch Controls: only the groups the model
  has; the chips that are on match Sony's app. (3) Pick another function for the left earbud:
  "Waiting for {name} to confirm…", then the chip moves and the right earbud keeps its
  function; tap the left earbud: it does the new function. Put it back. (4) Pick another noise
  control cycle, then step through it with the earbud or button set to noise control: it visits
  only the chosen modes. Put it back. (5) `dcx set <id> touch-sensor --right nothing` while the
  page is open: the right earbud's chip follows once the device confirms. Put it back.
  (6) Disconnect: every row says "Not connected", with "Changes are off while not connected."
  (7) If a group says "{name} did not report this setting." or "Device Center does not read touch
  controls on this model.", record it with the touch lines of `dcx status <id>`, which give the
  reason.
  (8) The XM4's page has no Touch Controls row and its Controls & Gestures page is unchanged.
- **W-19b Sony v2 settings** (G141; `pending`, **needs v2 hardware**, as W-19). Open the device's
  page. (1) Its settings match Sony's app, "Every setting shows what the … last confirmed.", and
  there is no "use the `dcx` CLI" notice. Record the model, the firmware and `dcx status <id>`.
  (2) Pick another listening mode: "Waiting for {name} to confirm …", then it is confirmed and
  audible. In Ambient Sound move the level and Focus on voice. (3) Pick each preset, move one band
  and Clear Bass: the other bands keep their values. (4) Change DSEE, Speak-to-Chat, its
  sensitivity and duration, the pause and the auto power off; each confirms. Put everything back.
  (5) A row with a dash gives a reason; record it. On a WF-1000XM6 the listening mode and
  the bands are values with a reason and no control. On a WH-1000XM6 change the mode, the level and
  one of the ten bands: each confirms, the other nine bands keep their values, the preset becomes
  Custom, and the automatic ambient level and its sensitivity in Sony's app are as before. (6) Disconnect: the
  values stay, dated, and nothing can be changed.
- **W-20 OnePlus Nord Buds 4 settings** (G105; `pending`, **needs a Nord Buds 4**). Pair and
  connect them and open their page. Record the firmware and `dcx status <id>`. (1) The page has
  Noise control, Sound (EQ preset, Spatial audio, Dynamic bass read only) and Controls (In-ear
  detection, Dual connection read only), "Every setting shows what the earbuds last confirmed.",
  More with About, and no "use the `dcx` CLI" notice; what is on matches the OnePlus app.
  (2) Pick Transparency: "Waiting for {name} to confirm Transparency…" and every other control is
  off, then "Transparency · confirmed by the device" and the level row goes; listen that it is
  transparency. (3) Pick Noise Cancelling: Auto is asked for; pick Low, Mid and High in turn and
  each confirms. (4) Pick each EQ preset and each switch; each confirms and the earbuds follow
  it (in-ear detection: take an earbud out and the music pauses). Put everything back.
  (5) Change the noise mode on the earbuds themselves: the page follows. (6) If the strip says
  "Noise control: unrecognised value (0x…)", record the value with `dcx status <id>`: the noise
  report's width is not in the source. (7) Disconnect: every row says "Not connected", with
  "Changes are off while not connected." (8) If the page has the banner "These earbuds are recognised by their
  name. Only settings they have reported can be changed.": the values must match the OnePlus app, and each change must confirm;
  leave the page open for two minutes and record whether the banner goes.
- **W-21 Other OnePlus and Realme settings** (G105; `pending`, **needs one of the models**: Buds 4,
  Nord Buds 4 Pro, Buds Air 7, Air 7 Pro, Air 8, Wireless 3 or Wireless 5 ANC). As W-20, with
  the model's own rows: Adaptive (Buds 4) confirms and is what the OnePlus app calls it; the
  bass level is off until dynamic bass is on, then a level let go is confirmed and audible; each
  Realme preset and switch confirms. On the Buds Wireless 3 the page shows values only, and
  they match the Realme app. Record the model, the firmware and `dcx status <id>`.
- **W-22 Scenes by program** (`pending`: the whole row; that `EVENT_SYSTEM_FOREGROUND` reaches the app with its window
  closed to the tray). (1) Settings, Scenes: make a scene and open it; Add, then bring Notepad to the front: "Notepad.exe"
  is in the list. (2) On the same page turn "Put it on by program" on, use another window for a few seconds, then Notepad: the
  scene is put on about three seconds later, and settings marked "By hand only" are not changed. (3) Change one of the
  settings by hand, use another window and go back to Notepad: your change stays. (4) Close the window to the tray and
  repeat (2) with a second scene and program. (5) Turn the switch off: nothing changes any more.
- **W-23 Settings while a game runs** (`pending`: the whole row; needs a mouse or keyboard of the list in `docs/research/games.md`). (1) Settings, Games, "Add a game": the games of Steam are listed; choose one, take over "DPI now", save,
  and turn "Change with this game" on. (2) Start the game: within ten seconds the page says that it runs, and the mouse has the DPI. (3) Go to another window: it stays. (4) End the game: within fifteen seconds the DPI from before is
  back. (5) Start it again and unplug the mouse for a moment: it has the DPI of the game again after it is back. (6) End the game and unplug the mouse: it has its own stored DPI, not the game's. (7) While the game runs, end Device Center
  in the Task Manager and start it after the game: the DPI from before goes back. (8) "It is not in the list": start a program once; its name is shown and can be chosen. The same on Linux (a Steam game with and without Proton, and
  one from the menu) and on macOS.

### macOS (Apple silicon, macOS 11 or later)

- **M-0 Install.** Open `device-center-<v>-aarch64-apple-darwin.dmg` and drag `Device Center`
  to Applications. Copy `dcx`, which sits next to the app in the disk image, to a folder of your
  own (for example `~/bin`). The first launch: Finder › Applications › right-click
  `Device Center` › **Open** › Open. It is ad-hoc signed; Gatekeeper warns once.
  This is also how an update is installed where "Install and restart" is not possible (M-0b).
- **M-0b Update** (`pending`, needs a release newer than the installed app, and 0.1.23 or later installed). Settings ›
  Updates › **Install and restart**.
  - Expect the app to close and the new version to start by itself, with one window and one tray icon. Record whether
    macOS showed anything about App Management, a first launch, or Bluetooth, and whether mice and keyboards that
    needed Input Monitoring still work.
  - If the disk image opens instead, record that, and what macOS said. The old app must still start.
  - `ls -a /Applications | grep device-center-update` prints nothing.
  - `~/bin/dcx --version` is still the old one: that is expected.
- **M-1 Does `dcx` prompt or die** (do this first). In Terminal, run `~/bin/dcx list`.
  - Expect a Bluetooth permission prompt, for Terminal or for `dcx`. Allow it.
  - If the process instead ends with "Abort trap", or the log mentions a missing usage
    description, record it: the embedded plist did not take effect.
  - Capture `log show --last 2m --predicate 'process == "tccd"' > tcc.txt`. That file names
    apps, not devices, but read it before sharing.
- **M-2 App permission.** Launch the app. Expect the prompt to quote "device-center connects to
  the Bluetooth headphones you paired …". Allow it.
- **M-3 List.** As W-1, with `~/bin/dcx list`.
- **M-4 Battery.** As W-3.
- **M-5 Mode switch.** As W-4.
- **M-6 Live change.** As W-5.
- **M-7 Disconnect, nothing stale shown as current.** As W-6.
- **M-8 Reconnect.** As W-7.
- **M-9 App.** As W-8, without the console check.
- **M-10 Permission denied.**
  - Turn off device-center (and Terminal) in System Settings › Privacy & Security › Bluetooth.
    Run `~/bin/dcx list`: expect exactly `Cannot list paired Bluetooth devices: Bluetooth error:
    device-center is not allowed to use Bluetooth; allow it in the system's privacy settings`
    and exit 1.
  - With the XM4 still connected, open the app: the XM4 card shows that same reason followed by
    "If this stays after you fix it, switch the headphones off and on to try again."
  - Turn it back on **without touching the headphones**. Within a few seconds the app's XM4
    card shows battery and settings again (round-2 ruling R2-1: the first successful listing
    after the failed one retries the open once). If it still shows the reason after 10 s,
    switch the XM4 off and on. Record which of the two was needed in the report.
  - Also check Bluetooth off (Control Center): expect `Cannot list paired Bluetooth devices:
    Bluetooth error: the Bluetooth adapter is switched off`.
- **M-14 Connect and Disconnect.** As W-11 (1) to (3), with `~/bin/dcx`: Disconnect closes the
  XM4's Bluetooth link and Connect opens it again, each shown only once macOS reports it (the
  Bluetooth menu's state). Record whether audio comes back on its own after Connect (macOS
  opens the link; the headphones choose their profiles). Any paired device can be tried on
  macOS, not only audio ones. Connect is asynchronous on the IOBluetooth thread: during a
  connect to a switched-off XM4 (about 5 s), another device's connect or disconnect must still
  show up in `dcx list`. Record any disconnect that takes more than a second to answer
  (`closeConnection` waits on that thread). Optional: with Device Center's Bluetooth access turned off in
  System Settings > Privacy & Security > Bluetooth, Connect must say "Device Center is not
  allowed to use Bluetooth."
- **M-15 Galaxy Buds Pro** (optional). As W-12.
- **M-16 L2CAP and GATT devices** (optional). As W-13, with the macOS texts "L2CAP devices are
  not supported on macOS yet" and "Bluetooth LE (GATT) devices are not supported on macOS yet".
- **M-17 Sound codec** (feature 5). As W-15.
- **M-19 Connected devices and Address** (feature 6). As W-17.
- **M-11 Forget.** In the app, Forget › confirm. Expect the message "macOS does not let apps
  unpair a device; remove it in System Settings > Bluetooth". The pairing stays.
- **M-12 Identity facts (cold SDP cache).** With the XM4 connected: `dcx list` shows its UUIDs and
  PnP ID; repeat after a reboot of the Mac, and after the XM4 was paired on a different Mac or OS
  install. A paired device with a cold cache shows as "not identified yet", never "not
  recognised" or "not supported"; after M4b's one-shot SDP query it identifies and the card
  fills in. (Unverified before this gate: whether macOS keeps SDP records for every paired
  device across reboots.)

- **M-13 Radio change with nothing connecting, and Bluetooth not ready at login** (`pending`: the
  whole row; that `IOBluetoothHostController.powerState` is readable and changes within the 2 s
  poll, that `registerForConnectNotifications` works with no controller, and that a nil
  `defaultController` or power state `0xFF` is what macOS reports before `bluetoothd` is ready).
  (1) Switch the XM4 off and leave it paired. Start `dcx --log debug watch <id>` in a terminal and
  leave it open (`dcx list` lists once and exits, so it cannot show this), and open the app.
  Turn Bluetooth off in Control Center, then on: within about 3 s the running `dcx watch <id>` prints
  the relist line and the XM4 card is listed as not connected, without any device connecting and
  without a restart. (macOS has no scan, so Add device shows its "not on this platform" banner
  and never "Bluetooth is off"; the main window draws no listing error.) Repeat off and on
  twice. (2) Add the app to System Settings › General › Login
  Items, restart the Mac and log in: the app must start and, once Bluetooth is ready (give it a
  minute), show the paired devices without a restart. If it shows an error that never clears,
  that is a failure to record, with a screenshot of the app and the time it started. (`dcx` runs
  its own Bluetooth connection, so its output says nothing about the app's; the app writes no
  log yet.)
  (3) With the XM4 connected before the app starts and Bluetooth then toggled: after turning
  Bluetooth on the XM4 reconnects and the card recovers (the poll re-registers the disconnect
  notification). (4) If a device that connects after Bluetooth is turned on never shows as
  connected, the app's connect registration kept failing; it is retried on every 2 s poll. Watch
  the app's XM4 card, not `dcx` (a `dcx watch` started now registers on its own and usually at
  once, so it cannot show the app's failure), and record how long the card took to show the XM4
  connected, or that it never did.
- **M-18 Shortcuts** (`pending`: the whole row; that Carbon `RegisterEventHotKey` works from an
  app with no Accessibility permission, that a combination the system holds is refused, and that
  Core Audio's default output UID carries the XM4's address). As W-16 (1) to (7), with Command
  Option in place of Ctrl Alt if you prefer. In (5), macOS cannot say whether another app holds
  the keys: expect "The system did not accept … Nothing was set." for keys it refuses, and
  record any keys it accepted that another app also uses (which then works). macOS must not ask
  for the Accessibility or Input Monitoring permission at any step; record it if it does.
- **M-20 `dcx shortcut`** (`pending`: the whole row; that `dcx` reads Core Audio's default
  output and mutes the headset microphone from Terminal as the app does). As W-18 (1) to (5), with
  `~/bin/dcx` and `echo $?`. (6) Bind `~/bin/dcx shortcut mute` to keys with the system's own
  means (a Shortcuts app shortcut that runs a shell script, given keys in its details) and press
  them. Record any permission macOS asks for (Terminal or Shortcuts using the microphone, for
  example) and whether the microphone muted.
- **M-21 Sony v2 Touch Controls** (`pending`, **needs v2 hardware**). As W-19, with
  `~/bin/dcx`.
- **M-22 Disconnect from the macOS menu while the app is open** (`pending`: the whole row; that
  a connected headset's Core Audio device has a unique id beginning with its address, input and
  output, that it leaves the device list when macOS drops the audio, and how long it is gone
  while the headset switches between hands-free and A2DP). (1) With the Galaxy Buds Pro or the
  XM4 connected and the app open, run `system_profiler SPAudioDataType` and record whether the
  headset's devices show; then disconnect it from the Bluetooth menu in the menu bar. Within
  about 6 s the app's card and `~/bin/dcx list` show its link lost, with no reading shown as
  current, and `system_profiler SPBluetoothDataType` no longer lists it connected (no
  `Services: 0x800000 < ACL >`). (2) Connect it again from the Bluetooth menu: the card reads it
  again, with no restart. (3) Repeat (1) from System Settings › Bluetooth. (4) With the headset
  connected, start a call or a voice memo so macOS switches it to hands-free, stop, and repeat
  twice: the card must stay connected throughout. Record if it ever shows lost. (5) Quit the
  app, run `~/bin/dcx --log debug watch <id>` and repeat (1) and (4): each "audio reading" line
  says whether Core Audio could be read (`known`) and how many held devices have audio
  (`held_with_audio`). Record the lines with their times: how long the headset's audio is gone
  during a switch, if it ever is, and, if (1) did not work, whether `known` was `false` or
  `held_with_audio` never went to 0.
- **M-23 Scenes by program** (`pending`: the whole row; that `NSWorkspace` tells the app which program is in front
  and that macOS asks for no permission). As W-22, with TextEdit. The program is listed as "TextEdit".

### Linux (BlueZ)

Needs no headphones for L-1 and L-2. Use `bluetoothctl` for the power changes.

- **L-1 Adapter power with nothing connected** (`pending`: that BlueZ reports `Powered` changes
  on the adapter object to our stream). Start the app or `dcx watch` with Bluetooth on and no
  paired device connected. `bluetoothctl power off`: Add device shows "Bluetooth is off" and a
  connected card turns not-connected; `power on`: within a few seconds Add device scans again and
  paired cards appear, with no device connecting (`dcx --log debug watch <id>` shows the relist). Repeat twice.
- **L-2 No adapter at start** (`pending`: that `Session::default_adapter` fails while there is
  no adapter and that the 2 s poll then finds one). Stop the Bluetooth service
  (`sudo systemctl stop bluetooth`) or unplug a USB adapter, start the app: it must start and
  stay open. Start the service or plug the adapter: within a few seconds the devices appear,
  with no restart. Do not stop the service on a machine whose Bluetooth you need.
- **L-3 Identity of a device BlueZ has not read** (`pending`: the hardware case of carry n4). A
  paired device that is not connected and has no cached UUIDs or modalias (for example a device
  just paired from another machine's exported keys, or after `bluetoothctl remove` and re-pair
  without connecting) shows as "not identified yet", never "not supported"; connecting it
  fills the card in without a restart.
- **L-4 Sound codec** (feature 5; the reader's shape is observed, `docs/codec-capture.md`; this
  checks the app). With the XM4 connected and music
  playing, More › Connection: (1) the chips list LDAC, AAC, SBC and SBC XQ, the one in use ticked, and the More row names it. (2) Click AAC: the line
  says "Waiting for the sound system to switch to AAC…", music stops for a moment, and AAC is
  ticked only once the system's sound settings show the AAC profile. With a second headset on
  AAC, PipeWire refuses it: the line must say "The sound system did not switch. Still on LDAC."
  within about 2 s.
  (3) Click the first chip ("LDAC", or "Best available" while another codec plays) to go back.
  (4) Start a call or a recording that uses the headset microphone: the row shows mSBC (or CVSD)
  with "Call quality is in use…" and no chips; end it and the chips come back. (5) Optional:
  switch the profile to Off in the system's sound settings and record what the page shows.
- **L-5 Shortcuts** (`pending`: the whole row; that the desktop offers
  `org.freedesktop.portal.GlobalShortcuts` (GNOME 48 or later, KDE Plasma 6), that its dialog
  opens from "Choose keys…", and whether it keeps the keys after the app quits). With the XM4
  connected and playing: Settings › Shortcuts › "Choose keys…": the desktop's own window opens;
  choose Ctrl Alt N, Ctrl Alt M and Ctrl Alt H there. The rows show the keys as the desktop
  names them. Then as W-16 (1) to (4). Quit and start the app: record whether the rows still
  show the keys and whether they work, and whether Settings says the desktop may forget them.
  On a desktop without the portal, Settings says this desktop does not offer global shortcuts.
- **L-6 Connected devices and Address** (feature 6). As W-17; the address must equal the one
  `bluetoothctl devices` lists for the XM4.
- **L-7 `dcx shortcut` on a desktop without the portal** (`pending`: the whole row; that `dcx`
  reads PipeWire's default sink and changes the microphone through WirePlumber as the app does). On
  a desktop that does not offer `GlobalShortcuts` (for example Xfce, or GNOME before 48), with the
  XM4 connected and playing and the app running: Settings › Shortcuts says "This desktop does not
  offer global shortcuts to apps. In its keyboard settings, you can bind these commands instead:
  dcx shortcut next-mode, dcx shortcut mute and dcx shortcut connect." Then as W-18 (1) to (5),
  with `dcx` and `echo $?`. (6) Bind the three commands in the desktop's own keyboard settings
  (give `dcx` with its full path) and press each: each does what its command did.
- **L-8 Sony v2 Touch Controls** (`pending`, **needs v2 hardware**). As W-19, with `dcx`.
- **L-9 Actions** (`pending`: the whole row, on Linux, Windows and macOS; `docs/actions.md`). With a mouse
  or keyboard whose buttons can be changed: Settings › Actions › New action: (1) choose an installed
  program; "Try it" starts it. (2) On the page of a button, kind Actions, choose it: on Linux the
  desktop's window opens, then the device confirms; the button starts the program. (3) Close the app:
  the button does nothing. Start it again: the button works, and no window opens. (4) Allow typing, make
  a text with a letter such as "ß" or "é" and give it to a button: it comes whole into an editor. Hold
  Shift while pressing the button: it waits. (5) Record Ctrl C, Alt Tab, Ctrl V and play it; stop it from
  the tray while it plays: no key stays down. (6) Take the key away in the desktop's settings: a
  notification says so, and the page of the action. (7) "Delete…" › "Put the original back and delete":
  the button does what it did before. On Windows also with a program that runs as administrator in
  front: nothing is typed there.

Report per step: pass or fail, the OS version, the XM4 firmware from `dcx status`, the date and
the captured files.
