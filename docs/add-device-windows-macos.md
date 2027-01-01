# Add a device on Windows and macOS: plan

Not built. Today the Add device page pairs on Linux only; on Windows and macOS it says that adding
devices is not available yet, and a device paired in the system's settings appears in the sidebar.

Microsoft's pages were read as their published source (github.com/MicrosoftDocs, branch `docs`),
Apple's from developer.apple.com, all on 2027-01-01. Anything marked "unverified" is not stated by
those pages and has to be tried on a real computer.

## What both need

The seam exists: a system implements `Transport::scan` and `Transport::pair`
(`crates/dc-transport/src/link.rs`, types in `radio.rs`): a scan that reports `Found`, `Changed`,
`Gone` and adapter states, and one pairing at a time that reports progress and questions. `dc-api`, the app and `dcx` need no new screens. Rules that stay:

- Nearby lists only what this scan heard. A remembered device is never listed as nearby.
- Nothing is paired without our confirmation, and success is reported only when the system says the
  device is paired.
- A cancel or a timeout leaves nothing half paired. Where a system cannot promise that, the page
  must say so.
- No address is shown or logged.

## Windows

APIs (`Windows.Devices.Enumeration`, through the `windows` crate):

- Scan: a `DeviceWatcher` over association endpoints of both protocols, Bluetooth
  `{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}` and Bluetooth LE
  `{bb7bb05e-5972-42b5-94fc-76eaa7084d49}`, asking for `System.Devices.Aep.IsPresent`,
  `IsPaired` and `SignalStrength`. Microsoft says that a paired device is cached and found by the
  query whether or not it is there, so `IsPresent` decides what is nearby.
- Events: `Added`, `Updated`, `Removed`, `EnumerationCompleted`, `Stopped`. A restart waits for
  `Stopped`. The watcher has no documented "not heard for 30 s" rule (unverified how soon
  `Removed` or `IsPresent` false follow a device leaving), so we would need our own.
- Paired group: the list the app already reads.
- Pair: `DeviceInformation.Pairing.Custom`, handle `PairingRequested`, then `PairAsync` with the
  kinds we support: `ConfirmOnly`, `DisplayPin`, `ProvidePin`, `ConfirmPinMatch`. They map onto
  our existing questions.

Sources:
[pair devices](https://learn.microsoft.com/en-us/windows/apps/develop/devices-sensors/pair-devices),
[DevicePairingKinds](https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.devicepairingkinds),
[DeviceWatcher](https://learn.microsoft.com/en-us/uwp/api/windows.devices.enumeration.devicewatcher),
[device properties](https://learn.microsoft.com/en-us/windows/apps/develop/devices-sensors/device-information-properties),
[protocol ids](https://learn.microsoft.com/en-us/windows/apps/develop/devices-sensors/aep-service-class-ids),
[BluetoothDevice](https://learn.microsoft.com/en-us/uwp/api/windows.devices.bluetooth.bluetoothdevice).

What is asked of the person: our confirmation, then on a desktop Windows always shows its own
consent dialog for pairing, so there are two. Codes are asked in our dialog. No administrator
rights are mentioned; the `bluetooth` capability is listed for packaged apps (unverified what an
unpackaged app like ours needs).

What cannot be done, or needs care:

- Microsoft states that with `DisplayPin` a pairing the app cancels may still complete. After a
  cancel we must look again and, if it is paired, say so (not remove it without asking).
- Windows lets apps connect only Bluetooth audio devices, so "Connect" stays as it is today.
- There is no "trusted" step; the confirmation text must name only what Windows does.

Size: one Rust module for the scan and one for pairing in the Windows transport, roughly the size
of `bluez_scan.rs` plus `bluez_pair.rs` without their tests (an estimate, not measured), plus
the confirmation text per system.

## macOS

APIs (IOBluetooth, through the `objc2` bindings the app already uses):

- Scan: `IOBluetoothDeviceInquiry`. `inquiryLength` is in seconds (10 by default), inquiries that
  follow each other too fast are throttled, and name requests must not be made while the inquiry
  runs (Apple warns of a deadlock). So: run, report found devices, restart, and keep a row for a
  set time after it was last found.
- Paired group: `IOBluetoothDevice.pairedDevices()` (Apple: paired by any user of the Mac).
- Pair: `IOBluetoothDevicePair`, with its delegate's `devicePairingPINCodeRequest`,
  `devicePairingUserConfirmationRequest`, `devicePairingUserPasskeyNotification` and
  `devicePairingFinished`. `stop` cancels.

Sources:
[IOBluetoothDeviceInquiry](https://developer.apple.com/documentation/iobluetooth/iobluetoothdeviceinquiry),
[inquiryLength](https://developer.apple.com/documentation/iobluetooth/iobluetoothdeviceinquiry/inquirylength),
[IOBluetoothDevicePair](https://developer.apple.com/documentation/iobluetooth/iobluetoothdevicepair),
[delegate](https://developer.apple.com/documentation/iobluetooth/iobluetoothdevicepairdelegate),
[pairedDevices](https://developer.apple.com/documentation/iobluetooth/iobluetoothdevice/paireddevices()),
[NSBluetoothAlwaysUsageDescription](https://developer.apple.com/documentation/bundleresources/information-property-list/nsbluetoothalwaysusagedescription).

What is asked of the person: the system's Bluetooth permission (the app bundle needs
`NSBluetoothAlwaysUsageDescription`; the text in `packaging/macos/Info.plist` says today that the
app does not scan for other devices and has to change), our confirmation, and a code where the device needs one.
Unverified: whether macOS shows a prompt of its own during pairing, and how the permission behaves
for `dcx` started from a terminal.

What cannot be done: this inquiry is the classic one; devices that only use Bluetooth Low Energy
would need CoreBluetooth and are left out of the first version. Unverified: whether `stop` leaves
nothing paired.

Size: similar to Windows, with more care for the run loop: delegates need one, and results have to
be handed over to our async side. Start with a small trial program on a real Mac.

## Testing without hardware

- The app, `dcx` and `dc-api` are already tested on the scripted radio, on every system.
- Keep the mapping pure and test it on made-up facts: properties or delegate values to `Nearby`,
  system questions to our prompts, system results to our errors, the "gone after" clock.
- Check that it compiles for both systems in CI.
- What no test can show: that scanning finds anything, what the system's dialogs do, and what a
  cancel leaves behind. Each needs one run on a real computer with earbuds, a device with a code,
  and a cancel at each step, before the page offers pairing there.
