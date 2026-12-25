# Adding a device

Pairing from Device Center works on Linux with BlueZ only. On Windows and macOS the Add device page
says adding devices is not available on this system yet; pair the device in the system Bluetooth
settings and it then appears in the sidebar.

Mice, keyboards and headsets with a USB receiver need no pairing: plug the receiver or the cable in.

## In the app

Put the device in pairing mode, open **Add device**, and pick it from the list. The
list shows a guess at the model from the name ("Likely Galaxy Buds Pro"), and by default only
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
dcx pair a1b2c3d4         # short id from `dcx scan`, or the exact name
```

`dcx pair` prints the same facts as the app and asks `[y/N]` before it pairs anything; it needs a
terminal. What a newly paired device can do is in [status.md](status.md), and per model in
[devices.md](devices.md#pairing-a-device).
