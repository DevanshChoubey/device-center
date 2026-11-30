# Changelog

All notable changes are listed here, newest first. This project is pre-alpha: nothing below has
been checked on real hardware yet (see `docs/devices.md`).

## 0.1.0

First release. Linux only, Sony headphones and earbuds that speak Sony protocol v1, over BlueZ.

### Added

- `device-center`, the desktop app (egui):
  - Home: a card per paired device, and a "Needs attention" list.
  - A headphones page: battery levels, the link state and "Listening mode" (the modes the model
    reports, such as noise cancelling, ambient sound, wind noise reduction and off), with a
    "More" list that opens four pages:
    - Sound: equalizer preset (five presets are offered), six sliders (Clear Bass and five
      bands), and DSEE.
    - Controls: Speak-to-Chat on or off.
    - Battery: auto power off, switched between "when taken off" and off.
    - About: model and firmware.
    A page shows only the settings the model has.
  - Forget This Device, after a confirmation that names the device.
  - Settings, which for now only states the privacy facts of this build.
  - Follows the system light or dark theme.
- `dc`, the command line: `list`, `status`, `set` (mode, eq, eq-bands, speak-to-chat,
  speak-to-chat-config, dsee, pause-when-taken-off, auto-power-off, voice-notifications), `watch`
  and `record`.
- Device values are shown with how fresh they are. Unknown is shown as unknown, and a
  disconnected device never shows its last values as live.
- A setting counts as changed only when the device confirms it; the app and `dc set` wait for the
  confirmation and report it when it does not come.
- Local only: no network access, no account, no telemetry.

### Known limits

- Linux only. The Bluetooth backend is BlueZ over D-Bus, so BlueZ must be running. Windows and
  macOS have no Bluetooth backend yet and are not part of this release.
- The app shows settings for Sony protocol v1 only. `dc` also runs Sony protocol v2 models (for
  example WH-1000XM5) and the Samsung Galaxy Buds Pro, untested on hardware. The app lists a v2
  device with its battery and connection but says its settings are not available yet (dc-api has
  no v2 write path). It lists a Galaxy Buds Pro the same way but says to use `dc`, and the other 12
  Galaxy models are recognised but not supported yet. Every other brand is not supported yet, even
  though some of them show up in `dc list` as "not recognised".
- Nothing is marked Verified on hardware. The target model is the Sony WH-1000XM4; its hardware
  check is still open, so expect rough edges.
- Only one program can hold the headphones' control channel. Another app or daemon that holds it
  (for example `sonyd`) makes the headphones show as busy until you stop it.
- The app has no tray icon, no start at login and no alerts. It cannot yet change the other
  Speak-to-Chat options, pause when taken off or voice notifications, and it cannot change a
  timed auto power off (5 minutes to 3 hours); use `dc set` for those.
  Equalizer presets beyond the five the Sound page offers are shown by name but not selectable
  there.
- Prebuilt binaries are not signed, and there is no automatic update.
- The window is drawn with wgpu, so it needs a working Vulkan or OpenGL driver.
- The prebuilt binaries leave out the `--replay` option (running on recorded sessions), which is
  for tests and development.
