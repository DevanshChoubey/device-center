# Open plan: Bluetooth Low Energy on Windows and macOS

Written 2026-12-29. **Nothing of this is built, and nothing may be started before the owner decides the questions at the end.** It needs a real
device on each system.

## What is missing

JBL, QCY and TOZO, the Edifier models without a protocol of their own and the Atom Max are changed over a Bluetooth Low Energy link (GATT). Only Linux has it
(`crates/dc-transport/src/bluez_gatt.rs`). On Windows and macOS such a link is refused with a reason (`rfcomm_service` in `winrt.rs` and
`iobluetooth.rs`), and those devices are read over Google Fast Pair if they list it.

## What stays as it is

The front ends, the sessions, the protocols and their guards. The link stays behind `Transport` and the two profiles it has, `LinkProfile::Gatt` and
`LinkProfile::GattNamed`; what is recorded and masked stays the same.

## The steps, on each system

They are those of `bluez_gatt.rs`:

1. Find the second address of the device: an advert that names the paired address in the maker's own way (Edifier, QCY, TOZO), or one with the device's name (JBL). Search
   once for each connection, 30 seconds at most, and only while the paired device is connected.
2. Connect, look for the service and the characteristics, subscribe, and only then hand out the link.
3. Write as the maker's app does, with or without a response. A link that drops is tried once more on the address it had.
4. Let go of the link when the session ends.

| | Windows | macOS |
| :--- | :--- | :--- |
| Interface of the system | WinRT: `BluetoothLEAdvertisementWatcher`, `BluetoothLEDevice`, `GattSession` | CoreBluetooth: `CBCentralManager`, `CBPeripheral` |
| Where the code goes | `dc-transport-windows` (new features of the `windows` crate) | `dc-transport-macos` (a new crate for CoreBluetooth, which `cargo deny` must pass) |
| Knows the address of the other side | yes | **no**: macOS gives an id of its own. The paired address inside an advert can still be read. For JBL the session already compares the address that the device reports before it reads anything else |
| Permission | none for an ordinary desktop program | the one for Bluetooth, which the app asks for already |

## What is not known

- Whether these devices take a second connection from a computer that plays music to them. The Wave Buds 2 may refuse it on Linux.
- Whether Windows shows the paired device and its second address as one device, and which of the two it then connects.
- Whether macOS hides an advert of a device that is already connected.

## Tests that need no device

The choice of the right advert, the order of the steps, time limits and closing are tested with made-up adverts and characteristics, as on Linux. The clippy runs for both systems
cover the rest of the code; they show that it compiles, not that it works.

## In which order

Windows first, because most owners of these devices use it. One brand at first (JBL), read only, on a real device. Then changes. Then the others. macOS after that.

## Questions for the owner

1. Who tries it? Needed: one JBL (such as a Tune Flex 2 or Live 770NC), and one QCY or TOZO, on Windows and on a Mac.
2. Searching for adverts means that the computer listens for all devices near it for up to 30 seconds. On macOS the text of the permission says today: "It does not scan for other devices". That would no
   longer be true, so the text has to change first, and people may be asked again. Is that wanted?
3. Should the search start by itself when such a device connects, as on Linux, or only after a click?
