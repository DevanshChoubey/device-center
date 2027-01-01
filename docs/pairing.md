# Adding a device

Pairing from Device Center works on Linux with BlueZ only. On Windows and macOS the Add device page
says adding devices is not available on this system yet; pair the device in the system Bluetooth
settings and it then appears in the sidebar.

Mice, keyboards and headsets with a USB receiver need no pairing: plug the receiver or the cable in.

## In the app

Put the device in pairing mode (for most earbuds: open the case and hold its button until the light
blinks), open **Add device**, and pick it from the list.

**Nearby** lists only what this scan hears, over classic Bluetooth and Bluetooth Low Energy. A device
that is not in pairing mode, or is busy with another device, usually stays silent and is not listed.
A row goes about 30 seconds after the device was last heard (BlueZ's default). Devices without a
name are only counted ("4 more without a name"). An audio device that so far is heard over Low
Energy only has no Pair button, as its sound needs classic Bluetooth.

**Already paired with this computer** lists every device the system has paired, also those Device
Center has no controls for, with its state and "Open" or "Connect".

The list shows a guess at the model from the name ("Likely Galaxy Buds Pro"), and by default only
devices that look like audio devices; "Show all nearby" lists the rest. The app then shows what it
is about to do (the device, the model guess, what controls it would get, and that it pairs the
device with this computer, marks it trusted and connects it) and pairs only after you confirm. If
the device needs a code, the app asks you to compare it, type it, or type the one shown on the
device. Pairing stops by itself after 60 seconds, and cancelling removes anything half-paired.
After pairing, the app checks the model the device reports; the guess from the name is never shown
as the model.

## On the command line

```bash
dcx scan                  # nearby devices: short id, name, model guess
dcx scan --all            # also those that do not look like audio devices
dcx pair a1b2c3d4         # short id from `dcx scan`, or the exact name
```

`dcx pair` prints the same facts as the app and asks `[y/N]` before it pairs anything; it needs a
terminal. What a newly paired device can do is in [status.md](status.md), and per model in
[devices.md](devices.md#pairing-a-device).
